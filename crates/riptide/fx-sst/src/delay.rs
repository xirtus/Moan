// SPDX-License-Identifier: GPL-3.0-or-later
//! Dual Delay. Port of sst-effects `Delay.h` (Copyright 2018-2026 the Surge Synth Team and
//! various authors, GPL-3.0-or-later) as wired by Surge's `DelayEffect.cpp/.h` (Surge XT,
//! Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio),
//! GPL-3.0-or-later.
//!
//! Parameter groups (Surge `group_label` / `group_label_ypos`):
//! - Input (1): `input_channel`
//! - Delay Time (5): `time_left`, `time_right`
//! - Feedback/EQ (11): `feedback`, `crossfeed`, `lowcut`, `highcut`
//! - Modulation (21): `mod_rate`, `mod_depth`
//! - Output (27): `mix`, `width`
//!
//! `time_left`'s deform type picks the line mode (0 tape, 1 clean) and `time_right` can be
//! deactivated to follow the left time and mode. `feedback`'s deform picks the clipping mode
//! and its extend makes it bipolar; `crossfeed` extends to bipolar; `mod_depth` extends x6.
//! Both times and the rate are temposyncable.
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lag::SurgeLag;
use crate::local_bb::lipol::LipolSse;
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use alloc::vec;
use alloc::vec::Vec;
use symp_riptide_core::consts::{BLOCK_SIZE, FIRIPOL_M, FIRIPOL_N, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 5] = [
    ("Input", 1),
    ("Delay Time", 5),
    ("Feedback/EQ", 11),
    ("Modulation", 21),
    ("Output", 27),
];

pub const DLY_TIME_LEFT: usize = 0;
pub const DLY_TIME_RIGHT: usize = 1;
pub const DLY_FEEDBACK: usize = 2;
pub const DLY_CROSSFEED: usize = 3;
pub const DLY_LOWCUT: usize = 4;
pub const DLY_HIGHCUT: usize = 5;
pub const DLY_MOD_RATE: usize = 6;
pub const DLY_MOD_DEPTH: usize = 7;
pub const DLY_INPUT_CHANNEL: usize = 8;
pub const DLY_RESERVED: usize = 9;
pub const DLY_MIX: usize = 10;
pub const DLY_WIDTH: usize = 11;

const DLY_LINE_TAPE: i32 = 0;
const DLY_LINE_CLEAN: i32 = 1;
const NUM_DLY_LINE_MODES: i32 = 2;

const MAX_DELAY_LENGTH: usize = 1 << 18;

/// `Delay::paramAt`.
pub const PMD: [Pmd; 12] = [
    Pmd::float("Left", -8.0, 5.0, -1.0),
    Pmd::float("Right", -8.0, 5.0, -1.0),
    Pmd::float("Feedback", 0.0, 1.0, 0.0),
    Pmd::float("Crossfeed", 0.0, 1.0, 0.0),
    Pmd::float("Low Cut", -60.0, 70.0, -60.0),
    Pmd::float("High Cut", -60.0, 70.0, 70.0),
    Pmd::float("Rate", -7.0, 9.0, 0.0),
    Pmd::float("Depth", 0.0, 2.0, 0.0),
    Pmd::float("Channel", -1.0, 1.0, 0.0),
    Pmd::NONE,
    Pmd::float("Mix", 0.0, 1.0, 0.5),
    Pmd::float("Width", -24.0, 24.0, 0.0),
];

#[derive(Clone, Copy, Debug, Default)]
struct CleanRetime {
    active: f32,
    outgoing: f32,
    fade_remaining: i32,
    fade_weight: f32,
    fade_step: f32,
}

impl CleanRetime {
    fn instantize(&mut self, base: f32) {
        self.active = base;
        self.outgoing = base;
        self.fade_remaining = 0;
        self.fade_weight = 1.0;
        self.fade_step = 0.0;
    }
    fn request_target(&mut self, base: f32, fade_length: i32) {
        if self.fade_remaining > 0 {
            return;
        }
        if (base - self.active).abs() < 0.5 {
            return;
        }
        self.outgoing = self.active;
        self.active = base;
        self.fade_remaining = fade_length;
        self.fade_weight = 0.0;
        self.fade_step = 1.0 / fade_length as f32;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TapRead {
    Tape,
    CleanSteady,
    CleanFading,
}

pub struct DelayEffect {
    buffer: [Vec<f32>; 2],
    time: [SurgeLag<f32, true>; 2],
    mod_offset: [SurgeLag<f32, true>; 2],
    clean: [CleanRetime; 2],
    line_mode: [i32; 2],
    feedback: LipolSse<BLOCK_SIZE, false>,
    crossfeed: LipolSse<BLOCK_SIZE, false>,
    pan: LipolSse<BLOCK_SIZE, false>,
    mix: LipolSse<BLOCK_SIZE, false>,
    width_s: LipolSse<BLOCK_SIZE, false>,
    inithadtempo: bool,
    envf: f32,
    wpos: usize,
    lp: BiquadFilter,
    hp: BiquadFilter,
    lfophase: f64,
    lfo_val: f32,
    lfo_direction: bool,
    fb_sign: bool,
    ringout: i32,
    needs_init: bool,
}

impl DelayEffect {
    pub fn new(_storage: &Storage) -> Self {
        DelayEffect {
            buffer: [
                vec![0.0; MAX_DELAY_LENGTH + FIRIPOL_N],
                vec![0.0; MAX_DELAY_LENGTH + FIRIPOL_N],
            ],
            time: [SurgeLag::with_rate(0.0001); 2],
            mod_offset: [SurgeLag::with_rate(0.0001); 2],
            clean: [CleanRetime {
                fade_weight: 1.0,
                ..Default::default()
            }; 2],
            line_mode: [DLY_LINE_TAPE; 2],
            feedback: LipolSse::new(),
            crossfeed: LipolSse::new(),
            pan: LipolSse::new(),
            mix: LipolSse::new(),
            width_s: LipolSse::new(),
            inithadtempo: false,
            envf: 0.0,
            wpos: 0,
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            lfophase: 0.0,
            lfo_val: 0.0,
            lfo_direction: true,
            fb_sign: false,
            ringout: 10000000,
            needs_init: false,
        }
    }

    fn initialize(&mut self, s: &Storage, v: &Vals) {
        self.buffer[0].iter_mut().for_each(|x| *x = 0.0);
        self.buffer[1].iter_mut().for_each(|x| *x = 0.0);
        self.wpos = 0;
        self.lfophase = 0.0;
        self.envf = 0.0;
        self.lfo_val = 0.0;
        self.lfo_direction = true;
        self.fb_sign = false;
        self.lp.suspend();
        self.hp.suspend();
        self.inithadtempo = s.temposyncratio_inv != 0.0;
        self.setvars(s, v, true);
        self.inithadtempo = s.temposyncratio_inv != 0.0;
        self.needs_init = false;
    }

    fn clean_fade_samples(sr: f64, delay_samples: f32) -> i32 {
        let floor_samples = cvt_trunc_f64(sr * 0.01f32 as f64);
        let cap = cvt_trunc_f64(sr * 0.5f32 as f64);
        let v = cvt_trunc(0.5 * delay_samples.abs());
        let lo = (BLOCK_SIZE as i32).max(floor_samples);
        // std::clamp(v, lo, cap)
        if v < lo {
            lo
        } else if cap < v {
            cap
        } else {
            v
        }
    }

    fn setvars(&mut self, s: &Storage, v: &Vals, init: bool) {
        let mut init = init;
        if !self.inithadtempo && s.temposyncratio_inv != 0.0 {
            init = true;
            self.inithadtempo = true;
        }
        let mut fbp = v.f(DLY_FEEDBACK);
        self.fb_sign = false;
        if v.ext(DLY_FEEDBACK) {
            fbp = 2.0 * fbp - 1.0;
            if fbp < 0.0 {
                self.fb_sign = true;
            }
        }
        let fb = amp_to_linear(fbp.abs());
        let cf = amp_to_linear(v.fx(DLY_CROSSFEED));
        self.feedback.set_target_smoothed(fb);
        self.crossfeed.set_target_smoothed(cf);
        let lforate = s.envelope_rate_linear(-v.f(DLY_MOD_RATE)) * v.tsr(s, DLY_MOD_RATE);
        self.lfophase += lforate as f64;
        if self.lfophase > 0.5 {
            self.lfophase -= 1.0;
            self.lfo_direction = !self.lfo_direction;
        }
        let lfo_increment = (0.00000000001f32 + 2.0f32.powf(v.fx(DLY_MOD_DEPTH) * (1.0 / 12.0))
            - 1.0)
            * BLOCK_SIZE as f32;
        let ca = 0.99f32;
        if self.lfo_direction {
            self.lfo_val = ca * self.lfo_val + lfo_increment;
        } else {
            self.lfo_val = ca * self.lfo_val - lfo_increment;
        }
        let is_linked = if v.deact(DLY_TIME_RIGHT) {
            DLY_TIME_LEFT
        } else {
            DLY_TIME_RIGHT
        };
        let fir_offset = (FIRIPOL_N >> 1) as f64;
        let sr = s.samplerate as f64;
        let base_l = sr
            * v.tsr_inv(s, DLY_TIME_LEFT) as f64
            * s.note_to_pitch_ignoring_tuning(12.0 * v.f(DLY_TIME_LEFT)) as f64;
        let base_r = sr
            * v.tsr_inv(s, is_linked) as f64
            * s.note_to_pitch_ignoring_tuning(12.0 * v.f(is_linked)) as f64;
        self.time[0].new_value((base_l + self.lfo_val as f64 - fir_offset) as f32);
        self.time[1].new_value((base_r - self.lfo_val as f64 - fir_offset) as f32);
        self.mod_offset[0].new_value(self.lfo_val);
        self.mod_offset[1].new_value(-self.lfo_val);

        let as_line_mode = |d: i32| {
            if !(0..NUM_DLY_LINE_MODES).contains(&d) {
                DLY_LINE_TAPE
            } else {
                d
            }
        };
        let mode_l = as_line_mode(v.deform(DLY_TIME_LEFT));
        let mode_r = as_line_mode(v.deform(is_linked));
        if mode_l != self.line_mode[0] && mode_l == DLY_LINE_CLEAN {
            let b = self.time[0].v - self.mod_offset[0].v;
            self.clean[0].instantize(b);
        }
        if mode_r != self.line_mode[1] && mode_r == DLY_LINE_CLEAN {
            let b = self.time[1].v - self.mod_offset[1].v;
            self.clean[1].instantize(b);
        }
        self.line_mode = [mode_l, mode_r];
        if init {
            self.clean[0].instantize((base_l - fir_offset) as f32);
            self.clean[1].instantize((base_r - fir_offset) as f32);
        } else {
            let target_l = (base_l - fir_offset) as f32;
            let target_r = (base_r - fir_offset) as f32;
            self.clean[0].request_target(target_l, Self::clean_fade_samples(sr, target_l));
            self.clean[1].request_target(target_r, Self::clean_fade_samples(sr, target_r));
        }
        if init {
            for i in 0..2 {
                self.time[i].instantize();
                self.mod_offset[i].instantize();
            }
        }
        self.mix.set_target_smoothed(v.f(DLY_MIX));
        self.width_s
            .set_target_smoothed(s.db_to_linear(v.f(DLY_WIDTH)));
        self.pan
            .set_target_smoothed(v.f(DLY_INPUT_CHANNEL).clamp(-1.0, 1.0));
        self.lp.coeff_lp2b(
            BiquadFilter::calc_omega(s, v.f(DLY_HIGHCUT) as f64 / 12.0),
            0.707,
        );
        self.hp.coeff_hp(
            BiquadFilter::calc_omega(s, v.f(DLY_LOWCUT) as f64 / 12.0),
            0.707,
        );
        if init {
            for i in 0..2 {
                self.time[i].instantize();
                self.mod_offset[i].instantize();
            }
            self.feedback.instantize();
            self.crossfeed.instantize();
            self.mix.instantize();
            self.width_s.instantize();
            self.pan.instantize();
            self.lp.coeff_instantize();
            self.hp.coeff_instantize();
        }
    }

    #[inline]
    fn read_tap(buf: &[f32], s1x: &[f32], wpos: usize, time: f32, k: usize) -> f32 {
        let ti = cvt_trunc(time);
        let i_dtime = (BLOCK_SIZE as i32).max(ti.min((MAX_DELAY_LENGTH - FIRIPOL_N - 1) as i32));
        let rp =
            ((wpos as i32 - i_dtime + k as i32) - FIRIPOL_N as i32) & (MAX_DELAY_LENGTH as i32 - 1);
        let rp = rp as usize;
        let so = FIRIPOL_N
            * cvt_trunc(FIRIPOL_M as f32 * ((i_dtime + 1) as f32 - time))
                .clamp(0, FIRIPOL_M as i32 - 1) as usize;
        let mut acc = [0.0f32; 4];
        for q in 0..3 {
            for l in 0..4 {
                let p = s1x[so + q * 4 + l] * buf[rp + q * 4 + l];
                acc[l] = if q == 0 { p } else { acc[l] + p };
            }
        }
        sum_ps_to_ss(acc)
    }

    fn read_run(
        &mut self,
        s1x: &[f32],
        ch: usize,
        run: TapRead,
        from: usize,
        to: usize,
        out: &mut [f32],
    ) {
        let wpos = self.wpos;
        for k in from..to {
            self.time[ch].process();
            self.mod_offset[ch].process();
            let buf = &self.buffer[ch];
            out[k] = match run {
                TapRead::Tape => Self::read_tap(buf, s1x, wpos, self.time[ch].v, k),
                TapRead::CleanSteady => Self::read_tap(
                    buf,
                    s1x,
                    wpos,
                    self.clean[ch].active + self.mod_offset[ch].v,
                    k,
                ),
                TapRead::CleanFading => {
                    let c = &mut self.clean[ch];
                    let gain_in = c.fade_weight;
                    let gain_out = 1.0 - c.fade_weight;
                    c.fade_weight += c.fade_step;
                    c.fade_remaining -= 1;
                    let mo = self.mod_offset[ch].v;
                    gain_in * Self::read_tap(buf, s1x, wpos, c.active + mo, k)
                        + gain_out * Self::read_tap(buf, s1x, wpos, c.outgoing + mo, k)
                }
            };
        }
    }

    fn read_channel(&mut self, s1x: &[f32], ch: usize, out: &mut [f32]) {
        if self.line_mode[ch] != DLY_LINE_CLEAN {
            self.read_run(s1x, ch, TapRead::Tape, 0, BLOCK_SIZE, out);
            return;
        }
        let fading = self.clean[ch].fade_remaining.clamp(0, BLOCK_SIZE as i32) as usize;
        if fading > 0 {
            self.read_run(s1x, ch, TapRead::CleanFading, 0, fading, out);
        }
        if fading < BLOCK_SIZE {
            self.read_run(s1x, ch, TapRead::CleanSteady, fading, BLOCK_SIZE, out);
        }
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        self.setvars(s, v, false);
        let s1x = &s.sinc.sinctable1x[..];
        let mut tl = [0.0f32; BLOCK_SIZE];
        let mut tr = [0.0f32; BLOCK_SIZE];
        let mut wb_l = [0.0f32; BLOCK_SIZE];
        let mut wb_r = [0.0f32; BLOCK_SIZE];
        self.read_channel(s1x, 0, &mut tl);
        self.read_channel(s1x, 1, &mut tr);
        if self.fb_sign {
            scale_by(-1.0, &mut tl);
            scale_by(-1.0, &mut tr);
        }
        match v.deform(DLY_FEEDBACK) {
            1 => {
                softclip_block(&mut tl);
                softclip_block(&mut tr);
            }
            2 => {
                tanh7_block(&mut tl);
                tanh7_block(&mut tr);
            }
            3 => {
                hardclip_block(&mut tl, 1.0);
                hardclip_block(&mut tr, 1.0);
            }
            4 => {
                hardclip_block(&mut tl, 8.0);
                hardclip_block(&mut tr, 8.0);
            }
            _ => {}
        }
        if !v.deact(DLY_HIGHCUT) {
            self.lp.process_block(&mut tl, &mut tr);
        }
        if !v.deact(DLY_LOWCUT) {
            self.hp.process_block(&mut tl, &mut tr);
        }
        self.pan
            .trixpan_blocks(data_l, data_r, &mut wb_l, &mut wb_r);
        self.feedback
            .mac_2_blocks_to(&tl, &tr, &mut wb_l, &mut wb_r);
        self.crossfeed
            .mac_2_blocks_to(&tl, &tr, &mut wb_r, &mut wb_l);
        let wpos = self.wpos;
        if wpos + BLOCK_SIZE >= MAX_DELAY_LENGTH {
            for k in 0..BLOCK_SIZE {
                self.buffer[0][(wpos + k) & (MAX_DELAY_LENGTH - 1)] = wb_l[k];
                self.buffer[1][(wpos + k) & (MAX_DELAY_LENGTH - 1)] = wb_r[k];
            }
        } else {
            self.buffer[0][wpos..wpos + BLOCK_SIZE].copy_from_slice(&wb_l);
            self.buffer[1][wpos..wpos + BLOCK_SIZE].copy_from_slice(&wb_r);
        }
        if wpos == 0 {
            for c in 0..2 {
                for k in 0..FIRIPOL_N {
                    self.buffer[c][k + MAX_DELAY_LENGTH] = self.buffer[c][k];
                }
            }
        }
        apply_stereo_width(&mut tl, &mut tr, &self.width_s);
        self.mix.fade_2_blocks_inplace(data_l, &tl, data_r, &tr);
        self.wpos = (self.wpos + BLOCK_SIZE) & (MAX_DELAY_LENGTH - 1);
    }
}

impl EffectStatics for DelayEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type_keep_label(&mut p[DLY_TIME_LEFT], Ct::envtime_delay_line_mode);
        set_type_keep_label(&mut p[DLY_TIME_RIGHT], Ct::envtime_linkable_delay);
        set_type(&mut p[DLY_FEEDBACK], Ct::dly_fb_clippingmodes, "Feedback");
        set_type_keep_label(&mut p[DLY_CROSSFEED], Ct::percent_with_extend_to_bipolar);
        set_type_keep_label(&mut p[DLY_LOWCUT], Ct::freq_audible_deactivatable_hp);
        set_type_keep_label(&mut p[DLY_HIGHCUT], Ct::freq_audible_deactivatable_lp);
        set_type_keep_label(&mut p[DLY_MOD_RATE], Ct::lforate);
        set_type_keep_label(&mut p[DLY_MOD_DEPTH], Ct::detuning);
        set_type_keep_label(&mut p[DLY_INPUT_CHANNEL], Ct::percent_bipolar_stereo);
        set_type_keep_label(&mut p[DLY_MIX], Ct::percent);
        set_type_keep_label(&mut p[DLY_WIDTH], Ct::decibel_narrow);
        configure_controls_from_fx_metadata(p, &PMD);
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[DLY_TIME_LEFT].val.f = -2.0;
        p[DLY_TIME_LEFT].deform_type = DLY_LINE_TAPE;
        p[DLY_TIME_RIGHT].val.f = -2.0;
        p[DLY_TIME_RIGHT].deform_type = DLY_LINE_TAPE;
        p[DLY_TIME_RIGHT].deactivated = false;
        p[DLY_FEEDBACK].val.f = 0.5;
        p[DLY_FEEDBACK].deform_type = 1;
        set_extend_range(&mut p[DLY_FEEDBACK], false);
        p[DLY_CROSSFEED].val.f = 0.0;
        set_extend_range(&mut p[DLY_CROSSFEED], false);
        p[DLY_LOWCUT].val.f = -24.0;
        p[DLY_LOWCUT].deactivated = false;
        p[DLY_HIGHCUT].val.f = 30.0;
        p[DLY_HIGHCUT].deactivated = false;
        p[DLY_MOD_RATE].val.f = -2.0;
        p[DLY_MOD_DEPTH].val.f = 0.0;
        set_extend_range(&mut p[DLY_MOD_DEPTH], false);
        p[DLY_INPUT_CHANNEL].val.f = 0.0;
        p[DLY_MIX].val.f = 0.5;
        p[DLY_WIDTH].val.f = 0.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], rev: i32, _current: i32) {
        if rev <= 15 {
            p[DLY_LOWCUT].deactivated = false;
            p[DLY_HIGHCUT].deactivated = false;
            p[DLY_TIME_RIGHT].deactivated = false;
        }
        if rev <= 17 {
            p[DLY_FEEDBACK].deform_type = 1;
        }
        if rev <= 18 {
            set_extend_range(&mut p[DLY_FEEDBACK], false);
        }
        if rev <= 21 {
            set_extend_range(&mut p[DLY_CROSSFEED], false);
            set_extend_range(&mut p[DLY_MOD_DEPTH], false);
        }
    }
}

impl Effect for DelayEffect {
    fn init(&mut self, ctx: &FxCtx) {
        let iv = init_values(ctx.fx.params);
        let v = Vals {
            params: ctx.fx.params,
            values: &iv,
        };
        self.initialize(ctx.storage, &v);
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        let v = Vals::from_ctx(ctx);
        if self.needs_init {
            self.initialize(ctx.storage, &v);
        }
        self.process_block(ctx.storage, &v, l, r);
    }
    fn suspend(&mut self) {
        self.needs_init = true;
    }
    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        let v = Vals::from_ctx(ctx);
        self.initialize(ctx.storage, &v);
    }
    fn get_ringout_decay(&self) -> i32 {
        -1
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
