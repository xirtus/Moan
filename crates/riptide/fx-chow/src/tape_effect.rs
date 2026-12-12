// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/TapeEffect.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury).
//!
//! Tape emulation, a port of the CHOW Tape Model plugin
//! (<https://github.com/jatinchowdhury18/AnalogTapeModel>,
//! <http://dafx2019.bcu.ac.uk/papers/DAFx2019_paper_3.pdf>): tone-tilt + hysteresis, playhead
//! loss, and degrade (chew + noise/filter/gain).
//!
//! Parameter groups (Surge `group_label` / ypos):
//! - "Hysteresis" (ypos 1): Drive, Saturation, Bias, Tone
//! - "Loss" (ypos 11): Speed, Gap, Spacing, Thickness
//! - "Degrade" (ypos 21): Depth, Amount, Variance
//! - "Output" (ypos 29): Mix
//!
//! Deactivation: Drive (`ct_tape_drive`), Speed (`ct_tape_speed`) and Depth
//! (`ct_percent_deactivatable`) switch off their whole section; the other members of each group
//! follow them through Surge's dynamic deactivation (see [`dynamic_deactivation_driver`]).
//! The hysteresis solver (RK2 / RK4 / NR4 / NR8) is the Drive parameter's `deform_type`.
use crate::local_bb::lipol::LipolPs;
use crate::local_bb::{clamp01, clamp1bp};
use crate::tape::chew::ChewProcessor;
use crate::tape::degrade::DegradeProcessor;
use crate::tape::hysteresis_processing::SolverType;
use crate::tape::hysteresis_processor::HysteresisProcessor;
use crate::tape::loss_filter::LossFilter;
use crate::tape::tone_control::ToneControl;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::fx::{reset_ctrltypes, Effect, FxCtx};
use symp_riptide_core::util::*;
use symp_riptide_core::{Ct, Parameter, Storage};

pub const TAPE_DRIVE: usize = 0;
pub const TAPE_SATURATION: usize = 1;
pub const TAPE_BIAS: usize = 2;
pub const TAPE_TONE: usize = 3;
pub const TAPE_SPEED: usize = 4;
pub const TAPE_GAP: usize = 5;
pub const TAPE_SPACING: usize = 6;
pub const TAPE_THICKNESS: usize = 7;
pub const TAPE_DEGRADE_DEPTH: usize = 8;
pub const TAPE_DEGRADE_AMOUNT: usize = 9;
pub const TAPE_DEGRADE_VARIANCE: usize = 10;
pub const TAPE_MIX: usize = 11;
pub const TAPE_NUM_CTRLS: usize = 12;

pub const GROUP_LABELS: [(&str, i32); 4] = [
    ("Hysteresis", 1),
    ("Loss", 11),
    ("Degrade", 21),
    ("Output", 29),
];

/// Surge's `TapeEffectDeact` (`ParameterDynamicDeactivationFunction`): the parameter index whose
/// `deactivated` flag drives parameter `idx`'s appearance, if any. A parameter "appears
/// deactivated" when its driver is deactivated.
pub fn dynamic_deactivation_driver(idx: usize) -> Option<usize> {
    match idx {
        TAPE_SATURATION | TAPE_BIAS | TAPE_TONE => Some(TAPE_DRIVE),
        TAPE_GAP | TAPE_SPACING | TAPE_THICKNESS => Some(TAPE_SPEED),
        TAPE_DEGRADE_AMOUNT | TAPE_DEGRADE_VARIANCE => Some(TAPE_DEGRADE_DEPTH),
        _ => None,
    }
}

pub struct TapeEffect {
    mix: LipolPs,
    makeup: LipolPs,
    l: [f32; BLOCK_SIZE],
    r: [f32; BLOCK_SIZE],
    hysteresis: HysteresisProcessor,
    tone_control: ToneControl,
    loss_filter: LossFilter,
    degrade: DegradeProcessor,
    chew: ChewProcessor,
    ringout: i32,
}

impl TapeEffect {
    pub fn new(storage: &Storage) -> Self {
        TapeEffect {
            mix: LipolPs::new(),
            makeup: LipolPs::new(),
            l: [0.0; BLOCK_SIZE],
            r: [0.0; BLOCK_SIZE],
            hysteresis: HysteresisProcessor::new(),
            tone_control: ToneControl::default(),
            loss_filter: LossFilter::new(storage, 48),
            degrade: DegradeProcessor::new([
                storage.rand_u32(),
                storage.rand_u32(),
                storage.rand_u32(),
            ]),
            chew: ChewProcessor::new([storage.rand_u32(), storage.rand_u32()]),
            ringout: 0,
        }
    }

    fn do_sample_rate_reset(&mut self, storage: &Storage) {
        let sr = storage.samplerate;
        self.hysteresis.reset(sr as f64);
        self.tone_control.prepare(sr as f64);
        self.loss_filter.prepare(storage, sr, BLOCK_SIZE);
        self.degrade.prepare_to_play(sr as f64, BLOCK_SIZE);
        self.chew.prepare(sr as f64, BLOCK_SIZE);
    }

    pub fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[TAPE_DRIVE].set_type_with_label(Ct::tape_drive, "Drive");
        p[TAPE_DRIVE].val_default.f = 0.85;
        p[TAPE_SATURATION].set_type_with_label(Ct::percent, "Saturation");
        p[TAPE_SATURATION].val_default.f = 0.5;
        p[TAPE_BIAS].set_type_with_label(Ct::percent, "Bias");
        p[TAPE_BIAS].val_default.f = 0.5;
        p[TAPE_TONE].set_type_with_label(Ct::percent_bipolar, "Tone");
        p[TAPE_TONE].val_default.f = 0.0;

        p[TAPE_SPEED].set_type_with_label(Ct::tape_speed, "Speed");
        p[TAPE_GAP].set_type_with_label(Ct::tape_microns, "Gap");
        p[TAPE_GAP].val_min.f = 1.0;
        p[TAPE_GAP].val_max.f = 50.0;
        p[TAPE_GAP].val_default.f = 10.0;
        p[TAPE_SPACING].set_type_with_label(Ct::tape_microns, "Spacing");
        p[TAPE_SPACING].val_min.f = 0.1;
        p[TAPE_SPACING].val_max.f = 20.0;
        p[TAPE_SPACING].val_default.f = 0.1;
        p[TAPE_THICKNESS].set_type_with_label(Ct::tape_microns, "Thickness");
        p[TAPE_THICKNESS].val_min.f = 0.1;
        p[TAPE_THICKNESS].val_max.f = 50.0;
        p[TAPE_THICKNESS].val_default.f = 0.1;

        p[TAPE_DEGRADE_DEPTH].set_type_with_label(Ct::percent_deactivatable, "Depth");
        p[TAPE_DEGRADE_DEPTH].val_default.f = 0.0;
        p[TAPE_DEGRADE_AMOUNT].set_type_with_label(Ct::percent, "Amount");
        p[TAPE_DEGRADE_AMOUNT].val_default.f = 0.0;
        p[TAPE_DEGRADE_VARIANCE].set_type_with_label(Ct::percent, "Variance");
        p[TAPE_DEGRADE_VARIANCE].val_default.f = 0.0;

        p[TAPE_MIX].set_type_with_label(Ct::percent, "Mix");
        p[TAPE_MIX].val_default.f = 1.0;
    }

    pub fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[TAPE_DRIVE].val.f = 0.85;
        p[TAPE_DRIVE].deactivated = false;
        p[TAPE_DRIVE].deform_type = SolverType::Rk4 as i32;
        p[TAPE_SATURATION].val.f = 0.5;
        p[TAPE_BIAS].val.f = 0.5;
        p[TAPE_TONE].val.f = 0.0;

        p[TAPE_SPEED].val.f = 30.0;
        p[TAPE_SPEED].deactivated = false;
        p[TAPE_SPACING].val.f = 0.1;
        p[TAPE_GAP].val.f = 1.0;
        p[TAPE_THICKNESS].val.f = 0.1;

        p[TAPE_DEGRADE_DEPTH].val.f = 0.0;
        p[TAPE_DEGRADE_DEPTH].deactivated = false;
        p[TAPE_DEGRADE_AMOUNT].val.f = 0.0;
        p[TAPE_DEGRADE_VARIANCE].val.f = 0.0;

        p[TAPE_MIX].val.f = 1.0;
    }
}

impl Effect for TapeEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.do_sample_rate_reset(ctx.storage);

        self.l = [0.0; BLOCK_SIZE];
        self.r = [0.0; BLOCK_SIZE];

        self.mix.set_target(1.0);
        self.mix.instantize();

        self.makeup.set_target(10.0f32.powf(9.0 / 20.0));
        self.makeup.instantize();
    }

    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.do_sample_rate_reset(ctx.storage);
    }

    fn process(&mut self, ctx: &FxCtx, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        let fx = &ctx.fx;
        self.l = *l;
        self.r = *r;

        if !fx.p(TAPE_DRIVE).deactivated {
            let thd = clamp01(fx.f(TAPE_DRIVE));
            let ths = clamp01(fx.f(TAPE_SATURATION));
            let thb = clamp01(fx.f(TAPE_BIAS));
            let tht = clamp1bp(fx.f(TAPE_TONE));
            let hysteresis_mode = fx.p(TAPE_DRIVE).deform_type;

            self.hysteresis.set_params(thd, ths, thb);
            self.hysteresis.set_solver(hysteresis_mode);
            self.tone_control.set_params(tht);

            self.tone_control.process_block_in(&mut self.l, &mut self.r);
            self.hysteresis.process_block(&mut self.l, &mut self.r);

            self.makeup.multiply_2_blocks(&mut self.l, &mut self.r);
        }

        if !fx.p(TAPE_SPEED).deactivated {
            let tls = limit_range(fx.f(TAPE_SPEED), 1.0, 30.0);
            let tlsp = limit_range(fx.f(TAPE_SPACING), 0.1, 20.0);
            let tlg = limit_range(fx.f(TAPE_GAP), 1.0, 50.0);
            let tlt = limit_range(fx.f(TAPE_THICKNESS), 0.1, 50.0);

            self.loss_filter.set_params(tls, tlsp, tlg, tlt);
            self.loss_filter
                .process(ctx.storage, &mut self.l, &mut self.r);
        }

        if !fx.p(TAPE_DEGRADE_DEPTH).deactivated {
            let tdd = clamp01(fx.f(TAPE_DEGRADE_DEPTH));
            let tda = clamp01(fx.f(TAPE_DEGRADE_AMOUNT));
            let tdv = clamp01(fx.f(TAPE_DEGRADE_VARIANCE));
            let chew_freq = 0.9 - (tda * 0.8);
            let chew_depth = tdd * 0.15;

            self.chew.set_params(chew_freq, chew_depth, tdv);
            self.chew.process_block(&mut self.l, &mut self.r);

            self.degrade.set_params(tdd, tda, tdv);
            self.degrade.process_block(&mut self.l, &mut self.r);
        }

        self.mix.set_target_smoothed(clamp01(fx.f(TAPE_MIX)));
        self.mix.fade_2_blocks_inplace(l, &self.l, r, &self.r);
    }

    fn suspend(&mut self) {}

    fn get_ringout_decay(&self) -> i32 {
        -1
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
