// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/DistortionEffect.{h,cpp}`.
//! Copyright the Surge Synth Team; Vember Audio / Claes Johanson (pre-2018).
//!
//! Parameter groups: Pre-EQ (0-3), Distortion (4, 5, 11), Post-EQ (6-9), Output (10).

use alloc::boxed::Box;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx, SLOWRATE_M1};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::halfrate::HalfRateFilter;
use crate::local_bb::lipol::LipolPsBlock;
use crate::local_bb::misc::set_extend_range;
use crate::local_bb::waveshapers::{ws_state_reset, WsState, WsTables, WsType};

pub const DIST_PREEQ_GAIN: usize = 0;
pub const DIST_PREEQ_FREQ: usize = 1;
pub const DIST_PREEQ_BW: usize = 2;
pub const DIST_PREEQ_HIGHCUT: usize = 3;
pub const DIST_DRIVE: usize = 4;
pub const DIST_FEEDBACK: usize = 5;
pub const DIST_POSTEQ_GAIN: usize = 6;
pub const DIST_POSTEQ_FREQ: usize = 7;
pub const DIST_POSTEQ_BW: usize = 8;
pub const DIST_POSTEQ_HIGHCUT: usize = 9;
pub const DIST_GAIN: usize = 10;
pub const DIST_MODEL: usize = 11;

const DIST_OS_BITS: usize = 2;
const DISTORTION_OS: usize = 1 << DIST_OS_BITS;

/// sst-filters `FXWaveShapers` (Distortion "Model" choices).
pub const FX_WAVESHAPERS: [WsType; 8] = [
    WsType::soft,
    WsType::hard,
    WsType::asym,
    WsType::sine,
    WsType::digital,
    WsType::ojd,
    WsType::fwrectify,
    WsType::fuzzsoft,
];

pub struct DistortionEffect {
    hr_a: HalfRateFilter,
    hr_b: HalfRateFilter,
    drive: LipolPsBlock,
    outgain: LipolPsBlock,
    ws_state: WsState,
    band1: BiquadFilter,
    band2: BiquadFilter,
    lp1: BiquadFilter,
    lp2: BiquadFilter,
    bi: usize,
    l: f32,
    r: f32,
    tables: Box<WsTables>,
    ringout: i32,
    pending_init: bool,
}

impl DistortionEffect {
    pub const RINGOUT_TIME: i32 = 1600;
    pub const RINGOUT_END: i32 = 320;

    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            hr_a: HalfRateFilter::new(3, false),
            hr_b: HalfRateFilter::new(3, true),
            drive: LipolPsBlock::new(),
            outgain: LipolPsBlock::new(),
            ws_state: Default::default(),
            band1: BiquadFilter::new(),
            band2: BiquadFilter::new(),
            lp1: BiquadFilter::new(),
            lp2: BiquadFilter::new(),
            bi: 0,
            l: 0.0,
            r: 0.0,
            tables: WsTables::new_boxed(),
            ringout: 0,
            pending_init: false,
        };
        s.lp1.set_block_size(BLOCK_SIZE * DISTORTION_OS);
        s.lp2.set_block_size(BLOCK_SIZE * DISTORTION_OS);
        s.drive.set_blocksize(BLOCK_SIZE);
        s.outgain.set_blocksize(BLOCK_SIZE);
        s
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        let s = ctx.storage;
        let fx = &ctx.fx;
        if init {
            let pregain = fx
                .p(DIST_PREEQ_GAIN)
                .get_extended(fx.p(DIST_PREEQ_GAIN).val.f);
            let postgain = fx
                .p(DIST_POSTEQ_GAIN)
                .get_extended(fx.p(DIST_POSTEQ_GAIN).val.f);
            let w = self
                .band1
                .calc_omega(s, (fx.p(DIST_PREEQ_FREQ).val.f / 12.0) as f64);
            self.band1
                .coeff_peak_eq(s, w, fx.p(DIST_PREEQ_BW).val.f as f64, pregain as f64);
            let w = self
                .band2
                .calc_omega(s, (fx.p(DIST_POSTEQ_FREQ).val.f / 12.0) as f64);
            self.band2
                .coeff_peak_eq(s, w, fx.p(DIST_POSTEQ_BW).val.f as f64, postgain as f64);
            let de = s.db_to_linear(fx.p(DIST_DRIVE).get_extended(fx.f(DIST_DRIVE)));
            self.drive.set_target_smoothed(de);
            self.outgain
                .set_target_smoothed(s.db_to_linear(fx.f(DIST_GAIN)));
        } else {
            let pregain = fx.p(DIST_PREEQ_GAIN).get_extended(fx.f(DIST_PREEQ_GAIN));
            let postgain = fx.p(DIST_POSTEQ_GAIN).get_extended(fx.f(DIST_POSTEQ_GAIN));
            let w = self
                .band1
                .calc_omega(s, (fx.f(DIST_PREEQ_FREQ) / 12.0) as f64);
            self.band1
                .coeff_peak_eq(s, w, fx.f(DIST_PREEQ_BW) as f64, pregain as f64);
            let w = self
                .band2
                .calc_omega(s, (fx.f(DIST_POSTEQ_FREQ) / 12.0) as f64);
            self.band2
                .coeff_peak_eq(s, w, fx.f(DIST_POSTEQ_BW) as f64, postgain as f64);
            let w = self
                .lp1
                .calc_omega(s, (fx.f(DIST_PREEQ_HIGHCUT) as f64 / 12.0) - 2.0);
            self.lp1.coeff_lp2b(w, 0.707);
            let w = self
                .lp2
                .calc_omega(s, (fx.f(DIST_POSTEQ_HIGHCUT) as f64 / 12.0) - 2.0);
            self.lp2.coeff_lp2b(w, 0.707);
            self.lp1.coeff_instantize();
            self.lp2.coeff_instantize();
        }
    }
}

impl Effect for DistortionEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.setvars(ctx, true);
        self.band1.suspend();
        self.band2.suspend();
        self.lp1.suspend();
        self.lp2.suspend();
        self.bi = 0;
        self.l = 0.0;
        self.r = 0.0;
        // Upstream zeroes R but leaves `init` as constructed; we start with init set.
        ws_state_reset(&mut self.ws_state);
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

        self.band1.process_block(data_l, data_r);

        let d_s = self.drive.get_target();
        let d_e = s.db_to_linear(fx.p(DIST_DRIVE).get_extended(fx.f(DIST_DRIVE)));
        self.drive.set_target_smoothed(d_e);

        let mut ringout_mul = 1.0f32;
        if self.ringout > Self::RINGOUT_TIME - Self::RINGOUT_END {
            ringout_mul = limit01(
                1.0 * (Self::RINGOUT_TIME - self.ringout - 1) as f32 / Self::RINGOUT_END as f32,
            );
        }
        self.outgain
            .set_target_smoothed(s.db_to_linear(fx.f(DIST_GAIN)) * ringout_mul);

        let fb = fx.f(DIST_FEEDBACK);
        let mut wsi = fx.i(DIST_MODEL);
        if wsi < 0 || wsi as usize >= FX_WAVESHAPERS.len() {
            wsi = 0;
        }
        let ws = FX_WAVESHAPERS[wsi as usize];

        let mut b_l = [0.0f32; BLOCK_SIZE << DIST_OS_BITS];
        let mut b_r = [0.0f32; BLOCK_SIZE << DIST_OS_BITS];

        self.drive.multiply_2_blocks(data_l, data_r);

        // FX waveshapers have value at wst_soft for 0; so don't add wst_soft here (like 1.9)
        let use_sse_shaper = ws as i32 >= WsType::sine as i32;
        let mut d_d = 0.0f32;
        let mut d_now = d_s;
        if use_sse_shaper {
            d_d = (d_e - d_s) / (BLOCK_SIZE * DIST_OS_BITS) as f32;
        }

        // DIGITAL maps zero input to a non-zero value; probe the shaper at zero with a
        // throw-away state to measure the DC offset, then subtract it.
        let mut dc_offset = 0.0f32;
        if use_sse_shaper {
            let mut probe = crate::local_bb::waveshapers::WsLane {
                r: [0.0; 4],
                init: false,
            };
            dc_offset = self.tables.shape(ws, &mut probe, 0.0, d_s);
        }

        // DIGITAL has its own drive normalisation; skip the 1/drive pre-scale for it so the
        // feedback loop gain stays at |fb|.
        let skip_drive_norm = ws == WsType::digital;
        let pre_hc = !fx.p(DIST_PREEQ_HIGHCUT).deactivated;
        let post_hc = !fx.p(DIST_POSTEQ_HIGHCUT).deactivated;

        for k in 0..BLOCK_SIZE {
            // denormal thingy
            let a: f32 = if k & 16 != 0 { 0.00000001 } else { -0.00000001 };
            let lin = data_l[k];
            let rin = data_r[k];
            for sidx in 0..DISTORTION_OS {
                self.l = lin + fb * self.l;
                self.r = rin + fb * self.r;
                if pre_hc {
                    self.lp1.process_sample_nolag(&mut self.l, &mut self.r);
                }
                if use_sse_shaper {
                    let (il, ir) = if skip_drive_norm {
                        (self.l, self.r)
                    } else {
                        let d_inv = 1.0 / d_now;
                        (self.l * d_inv, self.r * d_inv)
                    };
                    // lanes 2/3 carry zeros upstream
                    let res =
                        self.tables
                            .shape4(ws, &mut self.ws_state, [il, ir, 0.0, 0.0], [d_now; 4]);
                    self.l = res[0] - dc_offset;
                    self.r = res[1] - dc_offset;
                    d_now += d_d;
                } else {
                    self.l = self.tables.lookup(ws, self.l);
                    self.r = self.tables.lookup(ws, self.r);
                }
                self.l += a;
                self.r += a;
                if post_hc {
                    self.lp2.process_sample_nolag(&mut self.l, &mut self.r);
                }
                b_l[sidx + (k << DIST_OS_BITS)] = self.l;
                b_r[sidx + (k << DIST_OS_BITS)] = self.r;
            }
        }

        self.hr_a
            .process_block_d2(&mut b_l, &mut b_r, BLOCK_SIZE * 4);
        self.hr_b
            .process_block_d2(&mut b_l, &mut b_r, BLOCK_SIZE * 2);

        self.outgain
            .multiply_2_blocks_to(&b_l, &b_r, data_l, data_r);
        self.band2.process_block(data_l, data_r);
    }

    fn suspend(&mut self) {
        // Upstream `suspend()` is `init()`, which needs the parameters: defer it to the next
        // `process` / `process_only_control`.
        self.pending_init = true;
    }

    fn get_ringout_decay(&self) -> i32 {
        Self::RINGOUT_TIME
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for DistortionEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[DIST_PREEQ_GAIN].set_type_with_label(Ct::decibel_extendable, "Gain");
        p[DIST_PREEQ_FREQ].set_type_with_label(Ct::freq_audible, "Frequency");
        p[DIST_PREEQ_BW].set_type_with_label(Ct::bandwidth, "Bandwidth");
        p[DIST_PREEQ_HIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[DIST_DRIVE].set_type_with_label(Ct::decibel_narrow_extendable, "Drive");
        p[DIST_FEEDBACK].set_type_with_label(Ct::percent_bipolar, "Feedback");
        p[DIST_MODEL].set_type_with_label(Ct::distortion_waveshape, "Model");
        p[DIST_POSTEQ_GAIN].set_type_with_label(Ct::decibel_extendable, "Gain");
        p[DIST_POSTEQ_FREQ].set_type_with_label(Ct::freq_audible, "Frequency");
        p[DIST_POSTEQ_BW].set_type_with_label(Ct::bandwidth, "Bandwidth");
        p[DIST_POSTEQ_HIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[DIST_GAIN].set_type_with_label(Ct::decibel_narrow, "Gain");
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[DIST_PREEQ_GAIN].val.f = 0.0;
        p[DIST_PREEQ_FREQ].val.f = 0.0;
        p[DIST_PREEQ_BW].val.f = 2.0;
        p[DIST_PREEQ_HIGHCUT].deactivated = false;
        // `val.f = 0` on the int param zeroes the union
        p[DIST_MODEL].val.f = 0.0;
        p[DIST_MODEL].val.i = 0;
        p[DIST_POSTEQ_GAIN].val.f = 0.0;
        p[DIST_POSTEQ_FREQ].val.f = 0.0;
        p[DIST_POSTEQ_BW].val.f = 2.0;
        p[DIST_POSTEQ_HIGHCUT].deactivated = false;
        p[DIST_GAIN].val.f = 0.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev <= 11 {
            p[DIST_MODEL].val.i = 0;
            set_extend_range(&mut p[DIST_PREEQ_GAIN], false);
            set_extend_range(&mut p[DIST_POSTEQ_GAIN], false);
        }
        if srev <= 15 {
            p[DIST_PREEQ_HIGHCUT].deactivated = false;
            p[DIST_POSTEQ_HIGHCUT].deactivated = false;
        }
    }
}
