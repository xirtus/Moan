// SPDX-License-Identifier: GPL-3.0-or-later
//! Floaty Delay. Port of sst-effects `FloatyDelay.h` (Copyright 2018-2026 the Surge Synth Team,
//! GPL-3.0-or-later; inspired by a Reaper JS plug-in by Daniel Arena / remaincalm.org) as wired
//! by Surge's `FloatyDelayEffect.cpp/.h`.
//!
//! Parameter groups:
//! - Delay (1): `time`, `playrate`
//! - Feedback (7): `feedback`, `cutoff`, `resonance`
//! - Warp (15): `warp_rate`, `warp_width`, `pitch_warp_depth`, `filt_warp_depth`
//! - Output (25): `hp_freq`, `mix`
//!
//! Slot 11 is unused. No streaming fix-ups.
use crate::local_bb::cytomic_svf::{CytomicSvf, SvfMode};
use crate::local_bb::lipol::LipolSse;
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use crate::local_bb::simple_lfo::{LfoShape, SimpleLfo, SstRng};
use crate::local_bb::sinc_delay::SseSincDelayLine;
use symp_riptide_core::consts::{BLOCK_SIZE, FIRIPOL_N, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 4] =
    [("Delay", 1), ("Feedback", 7), ("Warp", 15), ("Output", 25)];

pub const FLD_TIME: usize = 0;
pub const FLD_PLAYRATE: usize = 1;
pub const FLD_FEEDBACK: usize = 2;
pub const FLD_CUTOFF: usize = 3;
pub const FLD_RESONANCE: usize = 4;
pub const FLD_WARP_RATE: usize = 5;
pub const FLD_WARP_WIDTH: usize = 6;
pub const FLD_PITCH_WARP_DEPTH: usize = 7;
pub const FLD_FILT_WARP_DEPTH: usize = 8;
pub const FLD_HP_FREQ: usize = 9;
pub const FLD_MIX: usize = 10;
const NUM_PARAMS: usize = 11;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::float("Time", -5.64386, 3.0, -1.73697),
    Pmd::float("Playrate", -5.0, 5.0, 1.0),
    Pmd::float("Feedback", 0.0, 1.0, 0.5),
    Pmd::float("Cutoff", -60.0, 70.0, 20.0),
    Pmd::float("Resonance", 0.0, 1.0, 0.5),
    Pmd::float("Rate", -3.0, 4.0, 0.0),
    Pmd::float("Width", 0.0, 1.0, 0.0),
    Pmd::float("Pitch Depth", 0.0, 1.0, 0.0),
    Pmd::float("Filter Depth", 0.0, 1.0, 0.0),
    Pmd::float("Low Cut", -60.0, 70.0, -60.0),
    Pmd::float("Mix", 0.0, 1.0, 0.3),
];

const MAX_DELAY_LENGTH: usize = 1 << 19;

pub struct FloatyDelayEffect {
    rng: SstRng,
    /// Captured at construction upstream (`int samplerate = this->sampleRate()`); refreshed on
    /// `sample_rate_reset` here.
    samplerate: i32,
    sample_rate_inv: f32,
    delay_line_l: SseSincDelayLine<MAX_DELAY_LENGTH>,
    delay_line_r: SseSincDelayLine<MAX_DELAY_LENGTH>,
    min_delay_length: f32,
    sine_lfo: SimpleLfo<BLOCK_SIZE>,
    noise_lfo1: SimpleLfo<BLOCK_SIZE>,
    noise_lfo2: SimpleLfo<BLOCK_SIZE>,
    input_filter: CytomicSvf,
    feedback_filter: CytomicSvf,
    dc_filter: CytomicSvf,
    hp_filter: CytomicSvf,
    time_lerp: LipolSse<BLOCK_SIZE, false>,
    mod_lerp_l: LipolSse<BLOCK_SIZE, false>,
    mod_lerp_r: LipolSse<BLOCK_SIZE, false>,
    rate_lerp: LipolSse<BLOCK_SIZE, false>,
    feedback_lerp: LipolSse<BLOCK_SIZE, false>,
    mix_lerp: LipolSse<BLOCK_SIZE, false>,
    read_head_move: f32,
    was_one: bool,
    ringout: i32,
    needs_init: bool,
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    let x = x.clamp(-1.5, 1.5);
    let xd = x as f64;
    (xd - 4.0 / 27.0 * xd * xd * xd) as f32
}

impl FloatyDelayEffect {
    pub fn new(s: &Storage) -> Self {
        FloatyDelayEffect {
            rng: SstRng::new(s.rand_u32()),
            samplerate: s.samplerate as f64 as i32,
            sample_rate_inv: (1.0 / s.samplerate as f64) as f32,
            delay_line_l: SseSincDelayLine::new(),
            delay_line_r: SseSincDelayLine::new(),
            min_delay_length: FIRIPOL_N as f32,
            sine_lfo: SimpleLfo::new(),
            noise_lfo1: SimpleLfo::new(),
            noise_lfo2: SimpleLfo::new(),
            input_filter: CytomicSvf::new(),
            feedback_filter: CytomicSvf::new(),
            dc_filter: CytomicSvf::new(),
            hp_filter: CytomicSvf::new(),
            time_lerp: LipolSse::new(),
            mod_lerp_l: LipolSse::new(),
            mod_lerp_r: LipolSse::new(),
            rate_lerp: LipolSse::new(),
            feedback_lerp: LipolSse::new(),
            mix_lerp: LipolSse::new(),
            read_head_move: 0.0,
            was_one: true,
            ringout: 10000000,
            needs_init: false,
        }
    }

    fn initialize(&mut self) {
        self.input_filter.init();
        self.feedback_filter.init();
        self.dc_filter.init();
        self.dc_filter.set_coeff_for_block(
            BLOCK_SIZE,
            SvfMode::Highpass,
            30.0,
            0.5,
            self.sample_rate_inv,
            0.0,
        );
        self.hp_filter.init();
        self.time_lerp.instantize();
        self.mod_lerp_l.instantize();
        self.mod_lerp_r.instantize();
        self.rate_lerp.instantize();
        self.feedback_lerp.instantize();
        self.mix_lerp.instantize();
        self.delay_line_l.clear();
        self.delay_line_r.clear();
        self.sine_lfo.attack(LfoShape::Sine);
        self.noise_lfo1.attack(LfoShape::SmoothNoise);
        self.noise_lfo2.attack(LfoShape::SmoothNoise);
        self.needs_init = false;
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        let wr = v.f(FLD_WARP_RATE);
        let ww = v.f(FLD_WARP_WIDTH);
        let pd = v.f(FLD_PITCH_WARP_DEPTH);
        let fd = v.f(FLD_FILT_WARP_DEPTH);
        let sr = self.samplerate;
        self.sine_lfo.process_block(
            s,
            sr,
            &mut self.rng,
            wr,
            0.0,
            LfoShape::Sine,
            false,
            1.0,
            0.0,
        );
        self.noise_lfo1.process_block(
            s,
            sr,
            &mut self.rng,
            wr + 1.0,
            0.0,
            LfoShape::SmoothNoise,
            false,
            1.0,
            0.0,
        );
        self.noise_lfo2.process_block(
            s,
            sr,
            &mut self.rng,
            wr + 1.0,
            0.0,
            LfoShape::SmoothNoise,
            false,
            1.0,
            0.0,
        );
        let sine = self.sine_lfo.last_target;
        let noise1 = self.noise_lfo1.last_target;
        let noise2 = self.noise_lfo2.last_target;
        let mut m_l = sine + noise1;
        let mut m_r = sine + (noise1 * (1.0 - ww)) + (noise2 * ww);
        let cutoff = v.f(FLD_CUTOFF);
        let freq_l = (440.0 * s.note_to_pitch_ignoring_tuning(cutoff + m_l * fd * 24.0))
            .clamp(20.0, 20000.0);
        let freq_r = (440.0 * s.note_to_pitch_ignoring_tuning(cutoff + m_r * fd * 24.0))
            .clamp(20.0, 20000.0);
        let freq_fb = 440.0 * s.note_to_pitch_ignoring_tuning(cutoff + 31.02);
        let res = v.f(FLD_RESONANCE);
        let sri = self.sample_rate_inv;
        self.input_filter.set_coeff_for_block_stereo(
            BLOCK_SIZE,
            SvfMode::Lowpass,
            freq_l,
            freq_r,
            res,
            res,
            sri,
            0.0,
            0.0,
        );
        self.feedback_filter.set_coeff_for_block_stereo(
            BLOCK_SIZE,
            SvfMode::Lowpass,
            freq_fb,
            freq_fb,
            0.55,
            0.55,
            sri,
            0.0,
            0.0,
        );
        self.dc_filter.retain_coeff_for_block();
        // std::pow(2, float) promotes to double; rateToSeconds returns float.
        let secs = 2.0f64.powf(v.f(FLD_TIME) as f64) as f32;
        let base_time = (secs.clamp(0.002, 8.0) as f64 * s.samplerate as f64) as f32;
        self.time_lerp.set_target(base_time);
        let mut time = [0.0f32; BLOCK_SIZE];
        self.time_lerp.store_block(&mut time);
        m_l *= pd;
        m_r *= pd;
        m_l *= 0.01225 * (base_time - 0.002) + 0.002;
        m_r *= 0.01225 * (base_time - 0.002) + 0.002;
        self.mod_lerp_l.set_target(m_l);
        self.mod_lerp_r.set_target(m_r);
        let mut mod_l = [0.0f32; BLOCK_SIZE];
        let mut mod_r = [0.0f32; BLOCK_SIZE];
        self.mod_lerp_l.store_block(&mut mod_l);
        self.mod_lerp_r.store_block(&mut mod_r);
        self.rate_lerp.set_target(v.f(FLD_PLAYRATE));
        let mut playrate = [0.0f32; BLOCK_SIZE];
        self.rate_lerp.store_block(&mut playrate);
        self.feedback_lerp.set_target(v.f(FLD_FEEDBACK));
        let mut feedback = [0.0f32; BLOCK_SIZE];
        self.feedback_lerp.store_block(&mut feedback);
        let mut dbuf_l = [0.0f32; BLOCK_SIZE];
        let mut dbuf_r = [0.0f32; BLOCK_SIZE];
        let mut smooth;
        let mut smooth_window = 256.0f32;
        let hp_freq = 440.0 * s.note_to_pitch_ignoring_tuning(v.f(FLD_HP_FREQ));
        self.hp_filter
            .set_coeff_for_block(BLOCK_SIZE, SvfMode::Highpass, hp_freq, 0.55, sri, 0.0);
        let sinctable = &s.sinc.sinctable[..];
        for i in 0..BLOCK_SIZE {
            let absrate = playrate[i].abs();
            let abs_rhm = self.read_head_move.abs();
            let adjusted_time = base_time * absrate;
            if abs_rhm >= adjusted_time {
                self.read_head_move = 0.0;
            }
            let mut read_pos = adjusted_time;
            read_pos -= if playrate[i] >= 0.0 {
                self.read_head_move
            } else {
                read_pos - self.read_head_move
            };
            let increment = if playrate[i] >= 0.0 {
                absrate - 1.0
            } else {
                absrate + 1.0
            };
            self.read_head_move += increment;
            let read_pos_l = (read_pos + mod_l[i]).max(self.min_delay_length);
            let read_pos_r = (read_pos + mod_r[i]).max(self.min_delay_length);
            if playrate[i] == 1.0 {
                smooth = 1.0;
                if !self.was_one {
                    if self.read_head_move > 1.0 {
                        self.read_head_move -= 1.0;
                    } else if self.read_head_move < 1.0 {
                        self.read_head_move += 1.0;
                    }
                    self.was_one = true;
                }
            } else {
                self.was_one = false;
                if playrate[i] < 0.0 {
                    smooth_window = 512.0;
                }
                let sm = smooth_window
                    .min(abs_rhm)
                    .min(smooth_window.min(adjusted_time - abs_rhm));
                let sm = sm.clamp(0.0, smooth_window);
                smooth = sm / smooth_window;
            }
            let mut from_l = self.delay_line_l.read(sinctable, read_pos_l) * smooth;
            let mut from_r = self.delay_line_r.read(sinctable, read_pos_r) * smooth;
            self.dc_filter
                .process_block_step_stereo(&mut from_l, &mut from_r);
            dbuf_l[i] = from_l;
            dbuf_r[i] = from_r;
            let mut in_l = data_l[i];
            let mut in_r = data_r[i];
            self.input_filter
                .process_block_step_stereo(&mut in_l, &mut in_r);
            let mut to_l = in_l + feedback[i] * dbuf_l[i];
            let mut to_r = in_r + feedback[i] * dbuf_r[i];
            self.feedback_filter
                .process_block_step_stereo(&mut to_l, &mut to_r);
            to_l = soft_clip(to_l);
            to_r = soft_clip(to_r);
            self.delay_line_l.write(to_l);
            self.delay_line_r.write(to_r);
        }
        self.hp_filter
            .process_block_stereo(&mut dbuf_l, &mut dbuf_r);
        self.mix_lerp.set_target(v.f(FLD_MIX));
        self.mix_lerp
            .fade_2_blocks_inplace(data_l, &dbuf_l, data_r, &dbuf_r);
    }

    /// Upstream `silentSamplesLength` (not part of the engine's `Effect` trait): samples of
    /// silence after which the tail is considered gone.
    pub fn silent_samples_length(s: &Storage, v: &Vals) -> usize {
        let t = 2.0f32.powf(v.f(FLD_TIME)) as f64 * v.tsr(s, FLD_TIME) as f64;
        (1.1 * t * s.samplerate as f64) as usize
    }
}

impl EffectStatics for FloatyDelayEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type_keep_label(&mut p[FLD_TIME], Ct::floaty_delay_time);
        set_type_keep_label(&mut p[FLD_PLAYRATE], Ct::floaty_delay_playrate);
        set_type_keep_label(&mut p[FLD_FEEDBACK], Ct::percent);
        set_type_keep_label(&mut p[FLD_CUTOFF], Ct::freq_audible);
        set_type_keep_label(&mut p[FLD_RESONANCE], Ct::percent);
        set_type_keep_label(&mut p[FLD_WARP_RATE], Ct::floaty_warp_time);
        set_type_keep_label(&mut p[FLD_WARP_WIDTH], Ct::percent);
        set_type_keep_label(&mut p[FLD_PITCH_WARP_DEPTH], Ct::percent);
        set_type_keep_label(&mut p[FLD_FILT_WARP_DEPTH], Ct::percent);
        set_type_keep_label(&mut p[FLD_HP_FREQ], Ct::freq_audible);
        set_type_keep_label(&mut p[FLD_MIX], Ct::percent);
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[FLD_MIX].val.f = 0.3;
        p[FLD_HP_FREQ].val.f = -60.0;
        p[FLD_TIME].val.f = -1.73697;
        p[FLD_PLAYRATE].val.f = 1.0;
        p[FLD_FEEDBACK].val.f = 0.5;
        p[FLD_WARP_RATE].val.f = 0.0;
        p[FLD_PITCH_WARP_DEPTH].val.f = 0.0;
        p[FLD_FILT_WARP_DEPTH].val.f = 0.0;
        p[FLD_WARP_WIDTH].val.f = 0.0;
        p[FLD_CUTOFF].val.f = 0.0;
        p[FLD_RESONANCE].val.f = 0.5;
    }
}

impl Effect for FloatyDelayEffect {
    fn init(&mut self, _ctx: &FxCtx) {
        self.initialize();
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        if self.needs_init {
            self.initialize();
        }
        let v = Vals::from_ctx(ctx);
        self.process_block(ctx.storage, &v, l, r);
    }
    fn suspend(&mut self) {
        self.initialize();
    }
    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.samplerate = ctx.storage.samplerate as f64 as i32;
        self.sample_rate_inv = (1.0 / ctx.storage.samplerate as f64) as f32;
        self.initialize();
    }
    fn get_ringout_decay(&self) -> i32 {
        -1
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
