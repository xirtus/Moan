// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/ConvolutionEffect.{h,cpp}`. Copyright the Surge Synth Team.
//!
//! Parameter groups: Impulse Response (0-3), Filter (4-7), Output (8).
//!
//! The IR comes from [`ConvolutionEffect::set_ir`] (upstream: the FX slot's `user_data`,
//! followed by `userDataChanged()`); see [`crate::ir_loader`] for WAV parsing. Size, Start and
//! Reverse rebuild the IR (fading the wet signal out and back in, at most every 0.2 s), as do
//! IR swaps on a running instance.
//!
//! Differences from upstream: the convolver is a native two-stage partitioned FFT convolver
//! (upstream: pffft `TwoStageConvolver`) and the IR resampler is a windowed-sinc one-shot
//! (upstream: r8brain `CDSPResampler`). IR rebuilds allocate, exactly where upstream does
//! (inside `process` when a rebuild is due or the sample rate changed).

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::ir_loader::IrData;
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::fft_convolver::TwoStageConvolver;
use crate::local_bb::fx_mod_control::SincDelayLine;
use crate::local_bb::lipol::{Lag, LipolPsBlock};
use crate::local_bb::misc::set_extend_range;
use crate::local_bb::resample::resample_oneshot;
use crate::local_bb::tilt::CytomicTilt;

pub const CONVOLUTION_DELAY: usize = 0;
pub const CONVOLUTION_SIZE: usize = 1;
pub const CONVOLUTION_START: usize = 2;
pub const CONVOLUTION_REVERSE: usize = 3;
pub const CONVOLUTION_TILT_CENTER: usize = 4;
pub const CONVOLUTION_TILT_SLOPE: usize = 5;
pub const CONVOLUTION_LOCUT_FREQ: usize = 6;
pub const CONVOLUTION_HICUT_FREQ: usize = 7;
pub const CONVOLUTION_MIX: usize = 8;

const Q: f64 = 0.707;
const REBUILD_FADE_SECONDS: f32 = 0.01;
const REBUILD_INTERVAL_SECONDS: f32 = 0.2;
const DELAY_SIZE: usize = 1 << 19;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rebuild {
    None,
    FadingOut,
    FadingIn,
}

fn normalize(l: &mut [f32], r: &mut [f32]) {
    let f = |acc: f32, x: &f32| acc + x * x;
    let max_l = l.iter().fold(0.0f32, f);
    let max_r = r.iter().fold(0.0f32, f);
    let max = max_l.max(max_r);
    if max > 1e-3 {
        let scale = (1.0 / (2.0 * max)).sqrt().min(2.0);
        l.iter_mut().for_each(|x| *x *= scale);
        r.iter_mut().for_each(|x| *x *= scale);
    }
}

/// Upstream `tiltDeact`: Tilt Slope follows Tilt Center's deactivation.
pub fn dynamic_deactivation(p: &[Parameter; N_FX_PARAMS], idx: usize) -> bool {
    idx == CONVOLUTION_TILT_SLOPE && p[CONVOLUTION_TILT_CENTER].deactivated
}

/// Upstream `getPrimaryDeactivationDriver`.
pub fn dynamic_deactivation_driver(idx: usize) -> Option<usize> {
    (idx == CONVOLUTION_TILT_SLOPE).then_some(CONVOLUTION_TILT_CENTER)
}

/// Upstream `expensive_to_change`: these params rebuild the IR.
pub const EXPENSIVE_TO_CHANGE: [usize; 3] =
    [CONVOLUTION_SIZE, CONVOLUTION_START, CONVOLUTION_REVERSE];

pub struct ConvolutionEffect {
    pub initialized: bool,
    ir: Option<IrData>,
    user_data_changed_pending: bool,
    rebuild: Rebuild,
    fade_level: f32,
    rebuild_cooldown_blocks: i32,
    ir_change_pending: bool,
    fade_to_dry: bool,
    fade_gain: [f32; BLOCK_SIZE],
    dry_l: [f32; BLOCK_SIZE],
    dry_r: [f32; BLOCK_SIZE],
    convolver_l: TwoStageConvolver,
    convolver_r: TwoStageConvolver,
    ir_size: usize,
    work_l: [f32; BLOCK_SIZE],
    work_r: [f32; BLOCK_SIZE],
    delayed_l: [f32; BLOCK_SIZE],
    delayed_r: [f32; BLOCK_SIZE],
    mix: LipolPsBlock,
    lc: BiquadFilter,
    hc: BiquadFilter,
    tilt: CytomicTilt,
    delay_l: SincDelayLine,
    delay_r: SincDelayLine,
    delay_time: Lag<true>,
    delay_latched: bool,
    old_samplerate: f32,
    old_convolution_size: f32,
    old_start: f32,
    old_reverse: f32,
    old_reverse_deactivated: bool,
    ringout: i32,
}

impl ConvolutionEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            initialized: false,
            ir: None,
            user_data_changed_pending: false,
            rebuild: Rebuild::None,
            fade_level: 1.0,
            rebuild_cooldown_blocks: 0,
            ir_change_pending: false,
            fade_to_dry: false,
            fade_gain: [0.0; BLOCK_SIZE],
            dry_l: [0.0; BLOCK_SIZE],
            dry_r: [0.0; BLOCK_SIZE],
            convolver_l: TwoStageConvolver::default(),
            convolver_r: TwoStageConvolver::default(),
            ir_size: 0,
            work_l: [0.0; BLOCK_SIZE],
            work_r: [0.0; BLOCK_SIZE],
            delayed_l: [0.0; BLOCK_SIZE],
            delayed_r: [0.0; BLOCK_SIZE],
            mix: LipolPsBlock::new(),
            lc: BiquadFilter::new(),
            hc: BiquadFilter::new(),
            tilt: CytomicTilt::default(),
            delay_l: SincDelayLine::new(DELAY_SIZE),
            delay_r: SincDelayLine::new(DELAY_SIZE),
            delay_time: Lag::new(0.001),
            delay_latched: false,
            old_samplerate: 0.0,
            old_convolution_size: 0.0,
            old_start: 0.0,
            old_reverse: 0.0,
            old_reverse_deactivated: false,
            ringout: 0,
        };
        s.mix.set_blocksize(BLOCK_SIZE);
        s
    }

    /// Set (or clear) the impulse response: upstream writes `user_data` then calls
    /// `userDataChanged()`. Call from the control side; the swap is applied at the next block
    /// (crossfaded if the effect is running).
    pub fn set_ir(&mut self, ir: Option<IrData>) {
        self.ir = ir;
        self.user_data_changed();
    }

    /// The current IR (upstream `user_data`), e.g. for patch saving.
    pub fn ir(&self) -> Option<&IrData> {
        self.ir.as_ref()
    }

    /// The IR name for display (`irname`).
    pub fn ir_name(&self) -> Option<&str> {
        self.ir.as_ref().map(|i| i.name.as_str())
    }

    fn user_data_changed(&mut self) {
        // Already running: the outgoing IR lives on in the convolvers through the fade out
        if self.initialized {
            self.ir_change_pending = true;
            return;
        }
        // upstream calls init() here; it needs the parameter values, so it runs next block
        self.user_data_changed_pending = true;
    }

    fn apply_pending_user_data(&mut self, ctx: &FxCtx) {
        if !self.user_data_changed_pending {
            return;
        }
        self.user_data_changed_pending = false;
        if self.initialized {
            self.ir_change_pending = true;
            return;
        }
        self.init(ctx);
        if self.initialized {
            self.rebuild = Rebuild::FadingIn;
            self.fade_level = 0.0;
            self.fade_to_dry = true;
        }
    }

    fn has_ir(&self) -> bool {
        self.ir.as_ref().is_some_and(|i| i.is_usable())
    }

    fn ir_params_changed(&self, p: &[Parameter; N_FX_PARAMS]) -> bool {
        p[CONVOLUTION_SIZE].val.f != self.old_convolution_size
            || p[CONVOLUTION_START].val.f != self.old_start
            || p[CONVOLUTION_REVERSE].val.f != self.old_reverse
            || p[CONVOLUTION_REVERSE].deactivated != self.old_reverse_deactivated
    }

    fn advance_fade(&mut self, s: &Storage) {
        let step = 1.0 / (REBUILD_FADE_SECONDS * s.samplerate);
        let delta = if self.rebuild == Rebuild::FadingOut {
            -step
        } else {
            step
        };
        for g in self.fade_gain.iter_mut() {
            self.fade_level = (self.fade_level + delta).clamp(0.0, 1.0);
            *g = self.fade_level;
        }
    }

    fn rebuild_due(&self, p: &[Parameter; N_FX_PARAMS]) -> bool {
        self.rebuild_cooldown_blocks == 0 && (self.ir_change_pending || self.ir_params_changed(p))
    }

    fn apply_rebuild(&mut self, ctx: &FxCtx) {
        self.ir_change_pending = false;
        self.rebuild_cooldown_blocks =
            (REBUILD_INTERVAL_SECONDS * ctx.storage.samplerate / BLOCK_SIZE as f32).ceil() as i32;
        if self.has_ir() {
            self.prep_ir(ctx);
        } else {
            self.initialized = false;
        }
    }

    fn end_fade_block(&mut self, ctx: &FxCtx) {
        if self.rebuild == Rebuild::FadingOut && self.fade_level == 0.0 {
            self.apply_rebuild(ctx);
            self.rebuild = if self.initialized {
                Rebuild::FadingIn
            } else {
                Rebuild::None
            };
        } else if self.rebuild == Rebuild::FadingIn && self.fade_level == 1.0 {
            self.rebuild = Rebuild::None;
            self.fade_to_dry = false;
        }
    }

    /// Everything is copied out of the IR here; the convolvers keep their own transformed copy.
    fn prep_ir(&mut self, ctx: &FxCtx) {
        let s = ctx.storage;
        let p = ctx.fx.params;
        let ir = match self.ir.as_ref() {
            Some(i) if i.is_usable() => i,
            _ => {
                self.initialized = false;
                return;
            }
        };
        // Resample to the engine rate (times Size) and normalize
        let input_rate = ir.samplerate;
        let output_rate = s.samplerate * p[CONVOLUTION_SIZE].val.f;
        let mut ir_l = resample_oneshot(&ir.left, input_rate as f64, output_rate as f64);
        let mut ir_r = match ir.right.as_ref() {
            Some(r) => {
                // upstream copies the right channel into the input buffer still holding the left
                // one (sized for it), so a shorter right channel keeps the left one's tail
                let mut rr = ir.left.clone();
                let n = r.len().min(rr.len());
                rr[..n].copy_from_slice(&r[..n]);
                resample_oneshot(&rr, input_rate as f64, output_rate as f64)
            }
            None => ir_l.clone(),
        };

        let start = p[CONVOLUTION_START].val.f;
        let (l_sub, r_sub): (&mut [f32], &mut [f32]) = if !p[CONVOLUTION_REVERSE].deactivated {
            let nl = ir_l.len();
            let nr = ir_r.len();
            let cl = (nl as f32 - (nl as f32 * start).floor()) as usize;
            let cr = (nr as f32 - (nr as f32 * start).floor()) as usize;
            let l_sub = &mut ir_l[..cl.min(nl)];
            let r_sub = &mut ir_r[..cr.min(nr)];
            let d = ((l_sub.len() as f32 * p[CONVOLUTION_REVERSE].val.f).floor() as usize)
                .min(l_sub.len());
            l_sub[d..].reverse();
            let dr = d.min(r_sub.len());
            r_sub[dr..].reverse();
            (l_sub, r_sub)
        } else {
            let nl = ir_l.len();
            let nr = ir_r.len();
            let ol = ((nl as f32 * start).floor() as usize).min(nl);
            let or = ((nr as f32 * start).floor() as usize).min(nr);
            (&mut ir_l[ol..], &mut ir_r[or..])
        };
        normalize(l_sub, r_sub);
        self.ir_size = l_sub.len();

        // 16k tail / 128 head for very long IRs (upstream's measured CPU trade-off)
        let mut tl_size = 0usize;
        for i in 1..=14 {
            tl_size = 1 << i; // maxes out at 16384
            let div = self.ir_size / tl_size;
            if div <= 8 {
                break;
            }
        }
        let mut hd_size = tl_size / 64;
        hd_size = hd_size.max(BLOCK_SIZE.max(16));
        // short IRs would get a tail block smaller than the head, which the convolver rejects
        tl_size = tl_size.max(hd_size);

        let mut ok = self.convolver_l.init(hd_size, tl_size, l_sub);
        ok = ok && self.convolver_r.init(hd_size, tl_size, r_sub);
        if !ok {
            // upstream reports "Error initializing the convolution engine"
            self.initialized = false;
            return;
        }
        self.initialized = true;
        self.old_samplerate = s.samplerate;
        self.old_convolution_size = p[CONVOLUTION_SIZE].val.f;
        self.old_start = p[CONVOLUTION_START].val.f;
        self.old_reverse = p[CONVOLUTION_REVERSE].val.f;
        self.old_reverse_deactivated = p[CONVOLUTION_REVERSE].deactivated;
    }

    fn set_params(&mut self, ctx: &FxCtx) {
        let s = ctx.storage;
        let fx = &ctx.fx;
        let om = self
            .lc
            .calc_omega(s, fx.f(CONVOLUTION_LOCUT_FREQ) as f64 / 12.0);
        self.lc.coeff_hp(om, Q);
        let om = self
            .lc
            .calc_omega(s, fx.f(CONVOLUTION_HICUT_FREQ) as f64 / 12.0);
        self.hc.coeff_lp(om, Q);
        self.tilt.set_coeff_for_block(
            BLOCK_SIZE,
            440.0 * s.note_to_pitch_ignoring_tuning(fx.f(CONVOLUTION_TILT_CENTER)),
            0.0,
            s.samplerate_inv,
            s.db_to_linear(fx.f(CONVOLUTION_TILT_SLOPE) * 0.5),
        );
        self.mix.set_target_smoothed(fx.f(CONVOLUTION_MIX));
        let delay_samples = s.samplerate * fx.f(CONVOLUTION_DELAY);
        if delay_samples > 0.0 {
            self.delay_latched = true;
        }
        self.delay_time.new_value(delay_samples);
        self.delay_time.process();

        // The stream is interrupted by a sample rate change anyway, so there's nothing to fade
        if s.samplerate != self.old_samplerate {
            self.prep_ir(ctx);
            return;
        }
        if self.rebuild_cooldown_blocks > 0 {
            self.rebuild_cooldown_blocks -= 1;
        }
        if self.rebuild == Rebuild::None && self.rebuild_due(fx.params) {
            self.rebuild = Rebuild::FadingOut;
            self.fade_to_dry = !self.has_ir();
        }
    }
}

impl Effect for ConvolutionEffect {
    fn init(&mut self, ctx: &FxCtx) {
        // An IR can be removed from a running instance, so drop any previous convolver
        self.initialized = false;
        self.rebuild = Rebuild::None;
        self.fade_level = 1.0;
        self.rebuild_cooldown_blocks = 0;
        self.ir_change_pending = false;
        self.fade_to_dry = false;
        if !self.has_ir() {
            return;
        }
        self.prep_ir(ctx);
        let s = ctx.storage;
        let fx = &ctx.fx;
        let om = self
            .lc
            .calc_omega(s, fx.f(CONVOLUTION_LOCUT_FREQ) as f64 / 12.0);
        self.lc.coeff_hp(om, Q);
        let om = self
            .lc
            .calc_omega(s, fx.f(CONVOLUTION_HICUT_FREQ) as f64 / 12.0);
        self.hc.coeff_lp(om, Q);
        self.lc.coeff_instantize();
        self.hc.coeff_instantize();
        self.tilt.set_coeff(
            440.0 * s.note_to_pitch_ignoring_tuning(fx.f(CONVOLUTION_TILT_CENTER)),
            0.0,
            s.samplerate_inv,
            s.db_to_linear(fx.f(CONVOLUTION_TILT_SLOPE) * 0.5),
        );
        self.mix.set_target(fx.p(CONVOLUTION_MIX).val.f);
        self.delay_latched = false;
    }

    fn process(
        &mut self,
        ctx: &FxCtx,
        data_l: &mut [f32; BLOCK_SIZE],
        data_r: &mut [f32; BLOCK_SIZE],
    ) {
        self.apply_pending_user_data(ctx);
        if !self.initialized {
            return;
        }
        self.set_params(ctx);
        if !self.initialized {
            return;
        }
        let s = ctx.storage;
        let fx = &ctx.fx;

        for i in 0..BLOCK_SIZE {
            self.delay_l.write(data_l[i]);
            self.delay_r.write(data_r[i]);
        }
        if self.delay_time.v != 0.0 || self.delay_latched {
            let st = &s.sinc.sinctable[..];
            let delay_samples = self.delay_time.v.max(FIRIPOL_N as f32 / 2.0);
            for i in 0..BLOCK_SIZE {
                let d = delay_samples + (BLOCK_SIZE - 1 - i) as f32;
                self.delayed_l[i] = self.delay_l.read(st, d);
                self.delayed_r[i] = self.delay_r.read(st, d);
                if i < BLOCK_SIZE - 1 {
                    self.delay_time.process();
                }
            }
        } else {
            self.delayed_l = *data_l;
            self.delayed_r = *data_r;
        }

        self.convolver_l.process(&self.delayed_l, &mut self.work_l);
        self.convolver_r.process(&self.delayed_r, &mut self.work_r);

        if !fx.p(CONVOLUTION_TILT_CENTER).deactivated {
            self.tilt.process_block(&mut self.work_l, &mut self.work_r);
        }
        if !fx.p(CONVOLUTION_LOCUT_FREQ).deactivated {
            self.lc.process_block(&mut self.work_l, &mut self.work_r);
        }
        if !fx.p(CONVOLUTION_HICUT_FREQ).deactivated {
            self.hc.process_block(&mut self.work_l, &mut self.work_r);
        }

        let fading = self.rebuild != Rebuild::None;
        if fading {
            self.advance_fade(s);
            if self.fade_to_dry {
                self.dry_l = *data_l;
                self.dry_r = *data_r;
            } else {
                for i in 0..BLOCK_SIZE {
                    self.work_l[i] *= self.fade_gain[i];
                    self.work_r[i] *= self.fade_gain[i];
                }
            }
        }
        let (wl, wr) = (self.work_l, self.work_r);
        self.mix.fade_2_blocks_inplace(data_l, &wl, data_r, &wr);
        if fading {
            if self.fade_to_dry {
                for i in 0..BLOCK_SIZE {
                    data_l[i] = self.dry_l[i] + self.fade_gain[i] * (data_l[i] - self.dry_l[i]);
                    data_r[i] = self.dry_r[i] + self.fade_gain[i] * (data_r[i] - self.dry_r[i]);
                }
            }
            self.end_fade_block(ctx);
        }
    }

    fn process_only_control(&mut self, ctx: &FxCtx) {
        self.apply_pending_user_data(ctx);
        if !self.initialized {
            return;
        }
        // Rung out, so there's no tail to protect: apply changes, and finish any fade, right away
        if self.rebuild_cooldown_blocks > 0 {
            self.rebuild_cooldown_blocks -= 1;
        }
        if self.rebuild == Rebuild::FadingOut
            || (self.rebuild == Rebuild::None && self.rebuild_due(ctx.fx.params))
        {
            self.apply_rebuild(ctx);
        }
        self.rebuild = Rebuild::None;
        self.fade_level = 1.0;
        self.fade_to_dry = false;
    }

    fn suspend(&mut self) {}

    fn get_ringout_decay(&self) -> i32 {
        if !self.initialized {
            return 0;
        }
        ((self.ir_size as f32 + self.delay_time.v) / BLOCK_SIZE as f32).ceil() as i32
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for ConvolutionEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[CONVOLUTION_DELAY].set_type_with_label(Ct::convolution_delay, "Pre-Delay");
        p[CONVOLUTION_SIZE].set_type_with_label(Ct::percent, "Size");
        p[CONVOLUTION_SIZE].val_min.f = 0.5;
        p[CONVOLUTION_SIZE].val_max.f = 2.0;
        p[CONVOLUTION_SIZE].val_default.f = 1.0;
        p[CONVOLUTION_SIZE].modulateable = false;
        p[CONVOLUTION_START].set_type_with_label(Ct::percent, "Start");
        p[CONVOLUTION_START].val_max.f = 0.9;
        p[CONVOLUTION_START].modulateable = false;
        p[CONVOLUTION_REVERSE].set_type_with_label(Ct::percent_deactivatable, "Reverse From");
        p[CONVOLUTION_REVERSE].val_max.f = 0.5;
        p[CONVOLUTION_REVERSE].modulateable = false;
        // Size/Start/Reverse are `expensive_to_change` upstream (see EXPENSIVE_TO_CHANGE)
        p[CONVOLUTION_TILT_CENTER]
            .set_type_with_label(Ct::freq_audible_deactivatable, "Tilt Center");
        set_extend_range(&mut p[CONVOLUTION_TILT_CENTER], false);
        p[CONVOLUTION_TILT_SLOPE].set_type_with_label(Ct::decibel_extra_narrow, "Tilt Slope");
        p[CONVOLUTION_LOCUT_FREQ].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[CONVOLUTION_HICUT_FREQ]
            .set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[CONVOLUTION_MIX].set_type_with_label(Ct::percent, "Mix");
        p[CONVOLUTION_MIX].val_default.f = 1.0;
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[CONVOLUTION_DELAY].val.f = 0.0;
        p[CONVOLUTION_SIZE].val.f = 1.0;
        p[CONVOLUTION_START].val.f = 0.0;
        p[CONVOLUTION_REVERSE].val.f = 0.0;
        p[CONVOLUTION_REVERSE].deactivated = true;
        p[CONVOLUTION_TILT_CENTER].deactivated = true;
        p[CONVOLUTION_TILT_SLOPE].val.f = 0.0;
        p[CONVOLUTION_LOCUT_FREQ].val.f = p[CONVOLUTION_LOCUT_FREQ].val_min.f;
        p[CONVOLUTION_LOCUT_FREQ].deactivated = true;
        p[CONVOLUTION_HICUT_FREQ].val.f = p[CONVOLUTION_HICUT_FREQ].val_max.f;
        p[CONVOLUTION_HICUT_FREQ].deactivated = true;
        p[CONVOLUTION_MIX].val.f = 1.0;
    }
}
