// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/CHOWEffect.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury).
//!
//! CHOW is a truculent distortion effect with characteristics and controls like a compressor's.
//! The original implementation: <https://github.com/Chowdhury-DSP/CHOW>.
//!
//! Parameter groups (Surge `group_label` / ypos):
//! - "Truculate" (ypos 1): Threshold, Ratio, Flip
//! - "Output" (ypos 9): Mix
use crate::local_bb::clamp01;
use crate::local_bb::lipol::LipolPs;
use crate::shared::oversampling::Oversampling;
use crate::shared::smoothed_value::SmoothedMult;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::fx::{reset_ctrltypes, Effect, FxCtx};
use symp_riptide_core::util::*;
use symp_riptide_core::{Ct, Parameter, Storage};

pub const CHOW_THRESH: usize = 0;
pub const CHOW_RATIO: usize = 1;
pub const CHOW_FLIP: usize = 2;
pub const CHOW_MIX: usize = 3;
pub const CHOW_NUM_CTRLS: usize = 4;

pub const GROUP_LABELS: [(&str, i32); 2] = [("Truculate", 1), ("Output", 9)];

const SMOOTH_STEPS: i32 = 200;

#[inline]
fn chow_process(x: f32, thresh_gain: f32, ratio: f32, flip: bool) -> f32 {
    let mut y = x;
    if !flip && x > thresh_gain {
        y = thresh_gain;
        y += (x - thresh_gain) / ratio;
    } else if flip && x < -thresh_gain {
        y = -thresh_gain;
        y += (x + thresh_gain) / ratio;
    }
    y
}

pub struct ChowEffect {
    cur_os: bool,
    l: [f32; BLOCK_SIZE],
    r: [f32; BLOCK_SIZE],
    makeup: LipolPs,
    mix: LipolPs,
    os: Oversampling<2>,
    thresh_smooth: SmoothedMult,
    ratio_smooth: SmoothedMult,
    pending_init: bool,
    ringout: i32,
}

impl ChowEffect {
    pub fn new(_storage: &Storage) -> Self {
        ChowEffect {
            cur_os: true,
            l: [0.0; BLOCK_SIZE],
            r: [0.0; BLOCK_SIZE],
            makeup: LipolPs::new(),
            mix: LipolPs::new(),
            os: Oversampling::new(),
            thresh_smooth: SmoothedMult::default(),
            ratio_smooth: SmoothedMult::default(),
            pending_init: false,
            ringout: 0,
        }
    }

    fn set_params(&mut self, ctx: &FxCtx) {
        let fx = &ctx.fx;
        let pt = fx.p(CHOW_THRESH);
        let thresh_clamped = limit_range(fx.f(CHOW_THRESH), pt.val_min.f, pt.val_max.f);
        let thresh_gain = ctx.storage.db_to_linear(thresh_clamped);

        // hand-tuned from several years ago...
        let pr = fx.p(CHOW_RATIO);
        let ratio = limit_range(fx.f(CHOW_RATIO), pr.val_min.f, pr.val_max.f);
        let mut makeup_gain = ctx
            .storage
            .db_to_linear((thresh_clamped / 12.0) * ((1.0 / ratio) - 1.0) - 1.0);

        makeup_gain *= if self.cur_os { 4.0 } else { 1.0 };
        self.makeup.set_target_smoothed(makeup_gain);

        self.thresh_smooth.set_target_value(thresh_gain);
        self.ratio_smooth.set_target_value(ratio);
    }

    fn process_block(&mut self, flip: bool) {
        for k in 0..BLOCK_SIZE {
            let cur_thresh = self.thresh_smooth.get_next_value();
            let cur_ratio = self.ratio_smooth.get_next_value();
            self.l[k] = chow_process(self.l[k], cur_thresh, cur_ratio, flip);
            self.r[k] = chow_process(self.r[k], cur_thresh, cur_ratio, flip);
        }
    }

    fn process_block_os(&mut self, flip: bool) {
        self.os.upsample(&self.l, &self.r);
        let mut cur_thresh = 0.0f32;
        let mut cur_ratio = 10.0f32;
        let mut cur_flip = false;
        let ratio = self.os.os_ratio();
        for k in 0..self.os.up_block_size() {
            if k % ratio == 0 {
                cur_thresh = self.thresh_smooth.get_next_value();
                cur_ratio = self.ratio_smooth.get_next_value();
                cur_flip = flip;
            }
            self.os.left_up[k] = chow_process(self.os.left_up[k], cur_thresh, cur_ratio, cur_flip);
            self.os.right_up[k] =
                chow_process(self.os.right_up[k], cur_thresh, cur_ratio, cur_flip);
        }
        self.os.downsample(&mut self.l, &mut self.r);
    }

    pub fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[CHOW_THRESH].set_type_with_label(Ct::decibel_attenuation_large, "Threshold");
        p[CHOW_RATIO].set_type_with_label(Ct::chow_ratio, "Ratio");
        p[CHOW_FLIP].set_type_with_label(Ct::bool, "Flip");
        p[CHOW_MIX].set_type_with_label(Ct::percent, "Mix");
        p[CHOW_MIX].val_default.f = 1.0;
    }

    pub fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[CHOW_THRESH].val.f = -24.0;
        p[CHOW_RATIO].val.f = 10.0;
        p[CHOW_MIX].val.f = 1.0;
    }
}

impl Effect for ChowEffect {
    fn init(&mut self, _ctx: &FxCtx) {
        self.pending_init = false;
        self.os.reset();
        self.makeup.set_target(1.0);
        self.mix.set_target(1.0);

        self.thresh_smooth.reset(SMOOTH_STEPS);
        self.ratio_smooth.reset(SMOOTH_STEPS);

        self.mix.instantize();
    }

    fn process(&mut self, ctx: &FxCtx, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        if self.pending_init {
            self.init(ctx);
        }
        self.set_params(ctx);

        self.l = *l;
        self.r = *r;

        // upstream reads the static (unmodulated) value of the bool flip parameter
        let flip = ctx.fx.p(CHOW_FLIP).b();
        if self.cur_os {
            self.process_block_os(flip);
        } else {
            self.process_block(flip);
        }

        self.makeup.multiply_2_blocks(&mut self.l, &mut self.r);

        self.mix.set_target_smoothed(clamp01(ctx.fx.f(CHOW_MIX)));
        self.mix.fade_2_blocks_inplace(l, &self.l, r, &self.r);
    }

    fn suspend(&mut self) {
        // upstream: suspend() { init(); } -- deferred to the next process() (needs the context)
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
