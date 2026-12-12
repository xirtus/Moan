// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/NeuronEffect.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury).
//!
//! Neuron is a distortion effect based on the Gated Recurrent Unit, a "neuron" model common in
//! recurrent neural networks, with a modulated comb filter in the recurrence. See
//! <https://jatinchowdhury18.medium.com/complex-nonlinearities-episode-10-gated-recurrent-distortion-6d60948323cf>.
//!
//! Parameter groups (Surge `group_label` / ypos):
//! - "Distortion" (ypos 1): Drive, Squash, Stab, Asymmetry, Bias
//! - "Comb" (ypos 13): Frequency, Separation
//! - "Modulation" (ypos 19): Waveform, Rate (deactivatable: LFO frozen, rate knob sets phase), Depth
//! - "Output" (ypos 27): Width, Gain
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::clamp01;
use crate::local_bb::fx_mod_control::FxModControl;
use crate::local_bb::lipol::{apply_stereo_width, LipolPs};
use crate::shared::delay_line::{DelayLine, InterpLinear};
use crate::shared::oversampling::Oversampling;
use crate::shared::smoothed_value::SmoothedLinear;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::fx::{reset_ctrltypes, Effect, FxCtx};
use symp_riptide_core::util::*;
use symp_riptide_core::{Ct, Parameter, Storage};

pub const NEURON_DRIVE_WH: usize = 0;
pub const NEURON_SQUASH_WF: usize = 1;
pub const NEURON_STAB_UF: usize = 2;
pub const NEURON_ASYM_UH: usize = 3;
pub const NEURON_BIAS_BF: usize = 4;
pub const NEURON_COMB_FREQ: usize = 5;
pub const NEURON_COMB_SEP: usize = 6;
pub const NEURON_LFO_WAVE: usize = 7;
pub const NEURON_LFO_RATE: usize = 8;
pub const NEURON_LFO_DEPTH: usize = 9;
pub const NEURON_WIDTH: usize = 10;
pub const NEURON_GAIN: usize = 11;
pub const NEURON_NUM_PARAMS: usize = 12;

pub const GROUP_LABELS: [(&str, i32); 4] = [
    ("Distortion", 1),
    ("Comb", 13),
    ("Modulation", 19),
    ("Output", 27),
];

const NUM_STEPS: i32 = 200;

pub struct NeuronEffect {
    wf: SmoothedLinear,
    wh: SmoothedLinear,
    uf: SmoothedLinear,
    uh: SmoothedLinear,
    bf: SmoothedLinear,
    delay1_smooth: SmoothedLinear,
    delay2_smooth: SmoothedLinear,
    y1: [f32; 2],
    dc_blocker: BiquadFilter,
    makeup: LipolPs,
    width: LipolPs,
    outgain: LipolPs,
    delay1: DelayLine<f32, InterpLinear>,
    delay2: DelayLine<f32, InterpLinear>,
    os: Oversampling<2>,
    mod_lfo: FxModControl,
    pending_init: bool,
    ringout: i32,
}

#[inline]
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

impl NeuronEffect {
    pub fn new(storage: &Storage) -> Self {
        let mut delay1 = DelayLine::new(1 << 18);
        let mut delay2 = DelayLine::new(1 << 18);
        // allocate now; init() then only clears them
        delay1.prepare(2);
        delay2.prepare(2);
        NeuronEffect {
            wf: SmoothedLinear::new(0.5),
            wh: SmoothedLinear::new(0.5),
            uf: SmoothedLinear::new(0.5),
            uh: SmoothedLinear::new(0.5),
            bf: SmoothedLinear::new(0.0),
            delay1_smooth: SmoothedLinear::new(0.0),
            delay2_smooth: SmoothedLinear::new(0.0),
            y1: [0.0; 2],
            dc_blocker: BiquadFilter::new(),
            makeup: LipolPs::new(),
            width: LipolPs::new(),
            outgain: LipolPs::new(),
            delay1,
            delay2,
            os: Oversampling::new(),
            mod_lfo: FxModControl::new(
                storage.samplerate,
                storage.samplerate_inv,
                storage.rand_u32(),
            ),
            pending_init: false,
            ringout: 0,
        }
    }

    #[inline]
    fn process_sample(&mut self, x: f32, y_prev: f32) -> f32 {
        let f = sigmoid(
            self.wf.get_next_value() * x
                + self.uf.get_next_value() * y_prev
                + self.bf.get_next_value(),
        );
        f * y_prev
            + (1.0 - f)
                * (self.wh.get_next_value() * x + self.uh.get_next_value() * f * y_prev).tanh()
    }

    fn set_params(&mut self, ctx: &FxCtx) {
        let storage = ctx.storage;
        let fx = &ctx.fx;
        let bf_clamped = clamp01(fx.f(NEURON_BIAS_BF));
        let wh_clamped = clamp01(fx.f(NEURON_DRIVE_WH));

        self.wf
            .set_target_value(clamp01(fx.f(NEURON_SQUASH_WF)) * 20.0);
        self.wh.set_target_value(storage.db_to_linear(wh_clamped));
        self.uf
            .set_target_value(clamp01(fx.f(NEURON_STAB_UF)) * 5.0);
        self.uh
            .set_target_value(clamp01(fx.f(NEURON_ASYM_UH)) * 0.9);
        self.bf.set_target_value(bf_clamped * 6.0 - 1.0);

        // tune delay length
        let freq_hz1 = (2.0 * 3.14159265358979323846)
            * 440.0
            * storage.note_to_pitch_ignoring_tuning(fx.f(NEURON_COMB_FREQ)) as f64;
        let freq_hz2 = (2.0 * 3.14159265358979323846)
            * 440.0
            * storage.note_to_pitch_ignoring_tuning(fx.f(NEURON_COMB_FREQ) + fx.f(NEURON_COMB_SEP))
                as f64;
        let delay_time_sec1 = 1.0f32 / freq_hz1 as f32;
        let delay_time_sec2 = 1.0f32 / freq_hz2 as f32;

        let os_ratio = self.os.os_ratio() as f32;
        self.delay1_smooth
            .set_target_value(delay_time_sec1 * 0.5 * storage.samplerate * os_ratio);
        self.delay2_smooth
            .set_target_value(delay_time_sec2 * 0.5 * storage.samplerate * os_ratio);

        // modulation settings
        let mwave = fx.i(NEURON_LFO_WAVE);
        let rate_p = fx.p(NEURON_LFO_RATE);
        let rate = storage.envelope_rate_linear(-limit_range(fx.f(NEURON_LFO_RATE), -8.0, 10.0))
            * if rate_p.temposync {
                storage.temposyncratio
            } else {
                1.0
            };
        let depth_val = limit_range(fx.f(NEURON_LFO_DEPTH), 0.0, 2.0);

        if rate_p.deactivated {
            let rmin = rate_p.val_min.f;
            let rmax = rate_p.val_max.f;
            let phase = clamp01((fx.f(NEURON_LFO_RATE) - rmin) / (rmax - rmin));
            self.mod_lfo
                .process_start_of_block(mwave, 0.0, depth_val, phase, 1.0);
        } else {
            self.mod_lfo
                .process_start_of_block(mwave, rate, depth_val, 0.0, 1.0);
        }

        // calc makeup gain
        let drive_makeup = |wh: f32| (-0.11898 * wh).exp() + 1.0;
        let bias_makeup = |bf: f32| 6.0 * bf.powf(7.5) + 0.9;
        let makeup_gain = drive_makeup(wh_clamped) * bias_makeup(bf_clamped);

        self.makeup.set_target_smoothed(makeup_gain);
        self.width
            .set_target_smoothed(storage.db_to_linear(fx.f(NEURON_WIDTH)));
        self.outgain
            .set_target_smoothed(storage.db_to_linear(fx.f(NEURON_GAIN)));
    }

    fn process_internal(&mut self, num_samples: usize) {
        for k in 0..num_samples {
            let xl = self.os.left_up[k];
            let xr = self.os.right_up[k];
            let yl = self.process_sample(xl, self.y1[0]);
            let yr = self.process_sample(xr, self.y1[1]);
            self.os.left_up[k] = yl;
            self.os.right_up[k] = yr;

            let lfo_val = 1.0 + 0.5 * self.mod_lfo.value();
            let d1 = self.delay1_smooth.get_next_value() * lfo_val;
            self.delay1.set_delay(d1);
            let d2 = self.delay2_smooth.get_next_value() * lfo_val;
            self.delay2.set_delay(d2);
            self.delay1.push_sample(0, yl);
            self.delay2.push_sample(1, yr);

            self.y1[0] = self.delay1.pop_sample(0);
            self.y1[1] = self.delay2.pop_sample(1);
            self.mod_lfo.process();
        }
    }

    pub fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[NEURON_DRIVE_WH].set_type_with_label(Ct::decibel_narrow, "Drive");
        p[NEURON_SQUASH_WF].set_type_with_label(Ct::percent, "Squash");
        p[NEURON_SQUASH_WF].val_default.f = 0.5;
        p[NEURON_STAB_UF].set_type_with_label(Ct::percent, "Stab");
        p[NEURON_STAB_UF].val_default.f = 0.5;
        p[NEURON_ASYM_UH].set_type_with_label(Ct::percent, "Asymmetry");
        p[NEURON_ASYM_UH].val_default.f = 1.0;
        p[NEURON_BIAS_BF].set_type_with_label(Ct::percent, "Bias");

        p[NEURON_COMB_FREQ].set_type_with_label(Ct::freq_audible, "Frequency");
        p[NEURON_COMB_FREQ].val_default.f = 70.0;
        p[NEURON_COMB_SEP].set_type_with_label(Ct::freq_mod, "Separation");

        p[NEURON_LFO_WAVE].set_type_with_label(Ct::fxlfowave, "Waveform");
        p[NEURON_LFO_RATE].set_type_with_label(Ct::lforate_deactivatable, "Rate");
        p[NEURON_LFO_DEPTH].set_type_with_label(Ct::percent, "Depth");

        p[NEURON_WIDTH].set_type_with_label(Ct::decibel_narrow, "Width");
        p[NEURON_GAIN].set_type_with_label(Ct::decibel_narrow, "Gain");
    }

    pub fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[NEURON_DRIVE_WH].val.f = 0.0;
        p[NEURON_SQUASH_WF].val.f = 0.5;
        p[NEURON_STAB_UF].val.f = 0.5;
        p[NEURON_ASYM_UH].val.f = 1.0;
        p[NEURON_BIAS_BF].val.f = 0.0;

        p[NEURON_COMB_FREQ].val.f = 70.0;
        p[NEURON_COMB_SEP].val.f = 0.5;

        p[NEURON_LFO_WAVE].val.i = 0;
        p[NEURON_LFO_RATE].val.f = -2.0;
        p[NEURON_LFO_RATE].deactivated = false;
        p[NEURON_LFO_DEPTH].val.f = 0.0;

        p[NEURON_WIDTH].val.f = 0.0;
        p[NEURON_GAIN].val.f = 0.0;
    }
}

impl Effect for NeuronEffect {
    fn init(&mut self, ctx: &FxCtx) {
        let storage = ctx.storage;
        self.pending_init = false;
        self.wf.reset(NUM_STEPS);
        self.wh.reset(NUM_STEPS);
        self.uf.reset(NUM_STEPS);
        self.uh.reset(NUM_STEPS);
        self.bf.reset(NUM_STEPS);

        self.delay1_smooth.reset(NUM_STEPS);
        self.delay2_smooth.reset(NUM_STEPS);

        self.os.reset();

        self.delay1.prepare(2);
        self.delay2.prepare(2);
        self.delay1.set_delay(0.0);
        self.delay2.set_delay(0.0);

        self.y1 = [0.0; 2];

        self.dc_blocker.suspend();
        // (sic) omega = 35 / fs, without the 2 pi, as upstream
        self.dc_blocker
            .coeff_hp((35.0f32 / storage.samplerate) as f64, 0.707);
        self.dc_blocker.coeff_instantize();

        self.width.instantize();

        self.makeup.set_target(1.0);
        self.outgain.set_target(0.0);
    }

    fn process(&mut self, ctx: &FxCtx, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        if self.pending_init {
            self.pending_init = false;
            self.init(ctx);
        }
        self.set_params(ctx);

        self.os.upsample(l, r);
        let n = self.os.up_block_size();
        self.process_internal(n);
        self.os.downsample(l, r);

        self.dc_blocker.process_block_stereo(l, r);
        self.makeup.multiply_2_blocks(l, r);

        // scale width
        apply_stereo_width(l, r, &self.width);
        self.outgain.multiply_2_blocks(l, r);
    }

    fn suspend(&mut self) {
        // upstream: suspend() { init(); } -- init needs the context, so it runs at the start of
        // the next process() call (nothing touches the state in between).
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
