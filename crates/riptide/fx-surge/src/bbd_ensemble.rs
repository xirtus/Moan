// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/BBDEnsembleEffect.{h,cpp}` (ensemble with ChowDSP BBD delay
//! lines). Copyright the Surge Synth Team and Jatin Chowdhury (ChowDSP).
//!
//! Parameter groups: Input (0), Modulation (1-4), Delay (5-8), Output (9-11).

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::bbd::{BbdDelayLine, BbdNonlin};
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::fx_mod_control::{FxModControl, ModWave, SincDelayLine};
use crate::local_bb::lipol::LipolPsBlock;
use crate::local_bb::misc::{clamp1bp, decode_ms, encode_ms};
use crate::local_bb::waveshapers::{WsTables, WsType};
use alloc::boxed::Box;

pub const ENS_INPUT_FILTER: usize = 0;
pub const ENS_LFO_FREQ1: usize = 1;
pub const ENS_LFO_DEPTH1: usize = 2;
pub const ENS_LFO_FREQ2: usize = 3;
pub const ENS_LFO_DEPTH2: usize = 4;
pub const ENS_DELAY_TYPE: usize = 5;
pub const ENS_DELAY_CLOCKRATE: usize = 6;
pub const ENS_DELAY_SAT: usize = 7;
pub const ENS_DELAY_FEEDBACK: usize = 8;
pub const ENS_WIDTH: usize = 9;
pub const ENS_MIX: usize = 10;
pub const ENS_OUTPUT_FILTER: usize = 11;

/// `EnsembleStages`
pub const ENS_SINC: i32 = 0;
pub const ENSEMBLE_STAGE_COUNT: i32 = 7;
const BBD_SIZES: [usize; 6] = [128, 256, 512, 1024, 2048, 4096];

/// Display names for the `Type` parameter (`ensemble_stage_name`).
pub fn ensemble_stage_name(i: i32) -> &'static str {
    match i {
        0 => "Digital Delay",
        1 => "BBD 128 Stages",
        2 => "BBD 256 Stages",
        3 => "BBD 512 Stages",
        4 => "BBD 1024 Stages",
        5 => "BBD 2048 Stages",
        6 => "BBD 4096 Stages",
        _ => "Error",
    }
}

pub fn ensemble_num_stages(i: i32) -> i32 {
    match i {
        0 => 512, // faking it :)!
        1 => 128,
        2 => 256,
        3 => 512,
        4 => 1024,
        5 => 2048,
        6 => 4096,
        _ => 1,
    }
}

fn calculate_filter_param_frequency(ctx: &FxCtx) -> f32 {
    let param_val = ctx.fx.f(ENS_INPUT_FILTER);
    let clock_rate = ctx.fx.f(ENS_DELAY_CLOCKRATE).max(0.01);
    let freq = 2.0f32
        * core::f32::consts::PI
        * 400.0
        * ctx.storage.note_to_pitch_ignoring_tuning(param_val);
    let freq_adjust = freq * (clock_rate * 0.01).powf(0.75);
    freq_adjust.min(25000.0)
}

const DELAY1_MS: f32 = 0.6;
const DELAY2_MS: f32 = 0.2;
const Q_VALS_2ND_ORDER_BUTTER: [f32; 2] = [(1.0 / 0.7654f64) as f32, (1.0 / 1.8478f64) as f32];
/// 6 kHz (when added to MIDI note 69 = A440)
pub const DEFAULT_FILTER_CUT: f32 = 45.2326448;

pub struct BbdEnsembleEffect {
    width: LipolPsBlock,
    mix: LipolPsBlock,
    l: [f32; BLOCK_SIZE],
    r: [f32; BLOCK_SIZE],
    /// 2 LFOs differing by 120 degrees in phase at outputs
    modlfos: [[FxModControl; 3]; 2],
    del_l: SincDelayLine,
    del_r: SincDelayLine,
    /// `[size][L1, L2, R1, R2]` for the six BBD sizes.
    bbds: [[BbdDelayLine; 4]; 6],
    bbd_saturation: BbdNonlin,
    block_counter: usize,
    fb_state_l: f32,
    fb_state_r: f32,
    dc_blocker: [BiquadFilter; 2],
    reconstr_filter: [BiquadFilter; 2],
    sinc_input_filter: BiquadFilter,
    tables: Box<WsTables>,
    ringout: i32,
    pending_init: bool,
}

impl BbdEnsembleEffect {
    pub fn new(storage: &Storage) -> Self {
        let mk = |n: usize| {
            [
                BbdDelayLine::new(n),
                BbdDelayLine::new(n),
                BbdDelayLine::new(n),
                BbdDelayLine::new(n),
            ]
        };
        let mut s = Self {
            width: LipolPsBlock::new(),
            mix: LipolPsBlock::new(),
            l: [0.0; BLOCK_SIZE],
            r: [0.0; BLOCK_SIZE],
            modlfos: Default::default(),
            del_l: SincDelayLine::new(8192),
            del_r: SincDelayLine::new(8192),
            bbds: [mk(128), mk(256), mk(512), mk(1024), mk(2048), mk(4096)],
            bbd_saturation: BbdNonlin::new(),
            block_counter: 0,
            fb_state_l: 0.0,
            fb_state_r: 0.0,
            dc_blocker: [BiquadFilter::new(), BiquadFilter::new()],
            reconstr_filter: [BiquadFilter::new(), BiquadFilter::new()],
            sinc_input_filter: BiquadFilter::new(),
            tables: WsTables::new_boxed(),
            ringout: 0,
            pending_init: false,
        };
        debug_assert_eq!(BBD_SIZES.len(), s.bbds.len());
        s.width.set_blocksize(BLOCK_SIZE);
        s.mix.set_blocksize(BLOCK_SIZE);
        s.sample_rate_reset_storage(storage);
        s
    }

    fn sample_rate_reset_storage(&mut self, s: &Storage) {
        for row in self.modlfos.iter_mut() {
            for m in row.iter_mut() {
                m.samplerate = s.samplerate;
                m.samplerate_inv = s.samplerate_inv;
            }
        }
        self.bbd_saturation.reset(s.samplerate);
        for row in self.bbds.iter_mut() {
            for d in row.iter_mut() {
                d.prepare(s.samplerate as f64);
            }
        }
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        let s = ctx.storage;
        let fx = &ctx.fx;
        // Butterworth highpass and output correction filter
        for i in 0..2 {
            let om = self.dc_blocker[i].calc_omega_from_hz(s, 50.0);
            self.dc_blocker[i].coeff_hp(om, Q_VALS_2ND_ORDER_BUTTER[i] as f64);
            let ofv = if init {
                fx.p(ENS_OUTPUT_FILTER).val.f
            } else {
                fx.f(ENS_OUTPUT_FILTER)
            };
            let om = self.reconstr_filter[i].calc_omega(s, (ofv / 12.0) as f64);
            self.reconstr_filter[i].coeff_lp(om, 0.7071);
            if !init {
                self.dc_blocker[i].coeff_instantize();
                self.reconstr_filter[i].coeff_instantize();
            }
        }
        let om = self.sinc_input_filter.calc_omega_from_hz(s, 20000.0);
        self.sinc_input_filter.coeff_lp(om, 0.7071);
        if init {
            self.width.set_target(0.0);
            self.mix.set_target(1.0);
            self.width.instantize();
            self.mix.instantize();
        } else {
            self.sinc_input_filter.coeff_instantize();
        }
    }

    fn feedback_gain(ctx: &FxCtx, bbd: bool) -> f32 {
        // the outputs of 2 delay lines are added, so the feedback has to stay below 0.5
        let base = (if bbd { 0.2f32 } else { 1.0 }) * ctx.fx.f(ENS_DELAY_FEEDBACK);
        0.49 * base.powf(0.5)
    }

    #[inline]
    fn lfo_times(&self, del0: f32, del1: f32, del2: f32) -> (f32, f32, f32) {
        let m = &self.modlfos;
        let t1 = del1 * m[0][0].value() + del2 * m[1][0].value() + del0;
        let t2 = del1 * m[0][1].value() + del2 * m[1][1].value() + del0;
        let t3 = del1 * m[0][2].value() + del2 * m[1][2].value() + del0;
        (t1, t2, t3)
    }

    #[inline]
    fn post_delay(&mut self, sidx: usize, outs: [f32; 4], fb_gain: f32) {
        self.fb_state_l = fb_gain * (outs[0] + outs[1]);
        self.fb_state_r = fb_gain * (outs[2] + outs[3]);
        // avoid DC build-up in the feedback path
        let (mut fl, mut fr) = (self.fb_state_l, self.fb_state_r);
        self.dc_blocker[0].process_sample_nolag(&mut fl, &mut fr);
        self.dc_blocker[1].process_sample_nolag(&mut fl, &mut fr);
        self.fb_state_l = fl;
        self.fb_state_r = fr;
        let ws = self.bbd_saturation.process_sample(outs);
        self.l[sidx] = ws[0] + ws[1];
        self.r[sidx] = ws[2] + ws[3];
        for i in 0..3 {
            for j in 0..2 {
                self.modlfos[j][i].process();
            }
        }
    }

    #[inline]
    fn pre_delay(&mut self, sidx: usize) {
        // reduce input by 3 dB
        self.l[sidx] *= 0.75;
        self.r[sidx] *= 0.75;
        // soft-clip input
        self.l[sidx] = self
            .tables
            .lookup(WsType::soft, self.l[sidx] + self.fb_state_l);
        self.r[sidx] = self
            .tables
            .lookup(WsType::soft, self.r[sidx] + self.fb_state_r);
    }

    fn process_sinc_delays(
        &mut self,
        ctx: &FxCtx,
        data_l: &[f32; BLOCK_SIZE],
        data_r: &[f32; BLOCK_SIZE],
        delay_center_ms: f32,
        delay_scale: f32,
    ) {
        let s = ctx.storage;
        self.l = *data_l;
        self.r = *data_r;
        let aa_cutoff = calculate_filter_param_frequency(ctx);
        self.sinc_input_filter.coeff_lp(
            2.0 * core::f64::consts::PI * aa_cutoff as f64 / s.samplerate as f64,
            0.7071,
        );
        self.sinc_input_filter
            .process_block(&mut self.l, &mut self.r);

        let sr = s.samplerate as f64;
        let del1 = (delay_scale as f64 * DELAY1_MS as f64 * 0.001 * sr) as f32;
        let del2 = (delay_scale as f64 * DELAY2_MS as f64 * 0.001 * sr) as f32;
        let del0 = (delay_center_ms as f64 * 0.001 * sr) as f32;
        self.bbd_saturation.set_drive(ctx.fx.f(ENS_DELAY_SAT));
        let fb_gain = Self::feedback_gain(ctx, false);
        let st = &s.sinc.sinctable[..];

        for sidx in 0..BLOCK_SIZE {
            self.pre_delay(sidx);
            self.del_l.write(self.l[sidx]);
            self.del_r.write(self.r[sidx]);
            // see the diagram in upstream issue #3743
            let (t1, t2, t3) = self.lfo_times(del0, del1, del2);
            let outs = [
                self.del_l.read(st, t1),
                self.del_l.read(st, t2),
                self.del_r.read(st, t2),
                self.del_r.read(st, t3),
            ];
            self.post_delay(sidx, outs, fb_gain);
        }
    }

    fn process_bbd_delays(
        &mut self,
        ctx: &FxCtx,
        which: usize,
        data_l: &[f32; BLOCK_SIZE],
        data_r: &[f32; BLOCK_SIZE],
        delay_center_ms: f32,
        delay_scale: f32,
    ) {
        let s = ctx.storage;
        self.l = *data_l;
        self.r = *data_r;
        // setting the filter frequency takes a while, so only do it every 4 blocks
        let bc = self.block_counter;
        self.block_counter += 1;
        if bc == 3 {
            let aa_cutoff = calculate_filter_param_frequency(ctx);
            for d in self.bbds[which].iter_mut() {
                d.set_filter_freq(aa_cutoff);
            }
            self.block_counter = 0;
        }
        self.bbd_saturation.set_drive(ctx.fx.f(ENS_DELAY_SAT));
        let fb_gain = Self::feedback_gain(ctx, true);
        let del1 = (delay_scale as f64 * DELAY1_MS as f64 * 0.001) as f32;
        let del2 = (delay_scale as f64 * DELAY2_MS as f64 * 0.001) as f32;
        let del0 = (delay_center_ms as f64 * 0.001) as f32;

        for sidx in 0..BLOCK_SIZE {
            self.pre_delay(sidx);
            let (t1, t2, t3) = self.lfo_times(del0, del1, del2);
            let d = &mut self.bbds[which];
            d[0].set_delay_time(t1);
            d[1].set_delay_time(t2);
            d[2].set_delay_time(t2);
            d[3].set_delay_time(t3);
            let (li, ri) = (self.l[sidx], self.r[sidx]);
            let outs = [
                d[0].process(li),
                d[1].process(li),
                d[2].process(ri),
                d[3].process(ri),
            ];
            self.post_delay(sidx, outs, fb_gain);
        }
        let g = s.db_to_linear(-8.0);
        for k in 0..BLOCK_SIZE {
            self.l[k] *= g;
            self.r[k] *= g;
        }
    }
}

impl Effect for BbdEnsembleEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.setvars(ctx, true);
        self.block_counter = 0;
        for row in self.bbds.iter_mut() {
            for d in row.iter_mut() {
                d.set_filter_freq(10000.0);
                d.set_delay_time(0.005);
            }
        }
        self.bbd_saturation.set_drive(0.5);
        self.fb_state_l = 0.0;
        self.fb_state_r = 0.0;
        for i in 0..2 {
            self.dc_blocker[i].suspend();
            self.reconstr_filter[i].suspend();
        }
        self.sinc_input_filter.suspend();
    }

    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.sample_rate_reset_storage(ctx.storage);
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

        // limit between 0.005 and 40 Hz with modulation
        let rate1 =
            s.envelope_rate_linear(-limit_range(fx.f(ENS_LFO_FREQ1), -7.64386, 5.322)) as f64;
        let rate2 =
            s.envelope_rate_linear(-limit_range(fx.f(ENS_LFO_FREQ2), -7.64386, 5.322)) as f64;
        let mut roff = 0.0f32;
        let onethird = (1.0f64 / 3.0) as f32;
        for i in 0..3 {
            self.modlfos[0][i].process_start_of_block(
                ModWave::Sine,
                rate1 as f32,
                fx.f(ENS_LFO_DEPTH1),
                roff,
                1.0,
            );
            self.modlfos[1][i].process_start_of_block(
                ModWave::Sine,
                rate2 as f32,
                fx.f(ENS_LFO_DEPTH2),
                roff,
                1.0,
            );
            roff += onethird;
        }

        let bbd_stages = fx.i(ENS_DELAY_TYPE);
        let clock_rate = fx.f(ENS_DELAY_CLOCKRATE).max(1.0); // make sure this is not zero!
        let num_stages = ensemble_num_stages(bbd_stages);
        let delay_center_ms = num_stages as f32 / (2.0 * clock_rate);
        // make sure total delay is always positive
        let delay_scale = 0.95 * delay_center_ms / (DELAY1_MS + DELAY2_MS);

        match bbd_stages {
            ENS_SINC => self.process_sinc_delays(ctx, data_l, data_r, delay_center_ms, delay_scale),
            1..=6 => self.process_bbd_delays(
                ctx,
                (bbd_stages - 1) as usize,
                data_l,
                data_r,
                delay_center_ms,
                delay_scale,
            ),
            _ => {}
        }

        // output correction filter
        if !fx.p(ENS_OUTPUT_FILTER).deactivated {
            for i in 0..2 {
                let om =
                    self.reconstr_filter[i].calc_omega(s, (fx.f(ENS_OUTPUT_FILTER) / 12.0) as f64);
                self.reconstr_filter[i].coeff_lp(om, 0.7071);
                self.reconstr_filter[i].process_block(&mut self.l, &mut self.r);
            }
        }

        // scale width (`applyStereoWidth`)
        self.width.set_target_smoothed(clamp1bp(fx.f(ENS_WIDTH)));
        let mut m = [0.0f32; BLOCK_SIZE];
        let mut sd = [0.0f32; BLOCK_SIZE];
        encode_ms(&self.l, &self.r, &mut m, &mut sd);
        self.width.multiply_block(&mut sd);
        decode_ms(&m, &sd, &mut self.l, &mut self.r);

        self.mix.set_target_smoothed(clamp1bp(fx.f(ENS_MIX)));
        let (l, r) = (self.l, self.r);
        self.mix.fade_2_blocks_inplace(data_l, &l, data_r, &r);
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for BbdEnsembleEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[ENS_INPUT_FILTER].set_type_with_label(Ct::freq_audible, "Anti-Alias Filter");
        p[ENS_INPUT_FILTER].val_default.f = DEFAULT_FILTER_CUT;
        p[ENS_LFO_FREQ1].set_type_with_label(Ct::ensemble_lforate, "Frequency 1");
        p[ENS_LFO_DEPTH1].set_type_with_label(Ct::percent, "Depth 1");
        p[ENS_LFO_FREQ2].set_type_with_label(Ct::ensemble_lforate, "Frequency 2");
        p[ENS_LFO_DEPTH2].set_type_with_label(Ct::percent, "Depth 2");
        p[ENS_DELAY_TYPE].set_type_with_label(Ct::ensemble_stages, "Type");
        // core's ct_ensemble_stages table uses the ARM64EC range (0..1); upstream is 0..6
        p[ENS_DELAY_TYPE].val_max.i = ENSEMBLE_STAGE_COUNT - 1;
        p[ENS_DELAY_CLOCKRATE].set_type_with_label(Ct::ensemble_clockrate, "Clock Rate");
        p[ENS_DELAY_SAT].set_type_with_label(Ct::percent, "Saturation");
        p[ENS_DELAY_SAT].val_default.f = 0.0;
        p[ENS_DELAY_FEEDBACK].set_type_with_label(Ct::percent, "Feedback");
        p[ENS_DELAY_FEEDBACK].val_default.f = 0.0;
        p[ENS_OUTPUT_FILTER]
            .set_type_with_label(Ct::freq_audible_deactivatable, "Reconstruction Filter");
        p[ENS_OUTPUT_FILTER].val_default.f = DEFAULT_FILTER_CUT;
        p[ENS_WIDTH].set_type_with_label(Ct::percent_bipolar, "Width");
        p[ENS_WIDTH].val_default.f = 1.0;
        p[ENS_MIX].set_type_with_label(Ct::percent, "Mix");
        p[ENS_MIX].val_default.f = 1.0;
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[ENS_INPUT_FILTER].val.f = DEFAULT_FILTER_CUT;
        // LFO 1 at .18 Hz and LFO 2 at 5.52 Hz; these go as 2^x
        p[ENS_LFO_FREQ1].val.f = 0.18f64.log2() as f32;
        p[ENS_LFO_FREQ2].val.f = 5.52f64.log2() as f32;
        p[ENS_LFO_DEPTH1].val.f = 1.0;
        p[ENS_LFO_DEPTH2].val.f = 0.6;
        p[ENS_DELAY_TYPE].val.i = 2;
        p[ENS_DELAY_CLOCKRATE].val.f = 40.0;
        p[ENS_DELAY_SAT].val.f = 0.0;
        p[ENS_DELAY_FEEDBACK].val.f = 0.0;
        p[ENS_OUTPUT_FILTER].val.f = DEFAULT_FILTER_CUT;
        p[ENS_OUTPUT_FILTER].deactivated = false;
        p[ENS_WIDTH].val.f = 1.0;
        p[ENS_MIX].val.f = 1.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev <= 22 {
            p[ENS_OUTPUT_FILTER].val.f = DEFAULT_FILTER_CUT;
            p[ENS_OUTPUT_FILTER].deactivated = true;
        }
    }
}
