// SPDX-License-Identifier: GPL-3.0-or-later
//! Rotary Speaker. Port of sst-effects `RotarySpeaker.h` (Copyright 2018-2026 the Surge Synth
//! Team; originally Surge 1, 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later, as
//! wired by Surge's `RotarySpeakerEffect.cpp/.h`.
//!
//! Parameter groups:
//! - Speaker (1): `horn_rate` (temposyncable), `rotor_rate`
//! - Amp (7): `drive` (deactivatable), `waveshape`
//! - Modulation (13): `doppler`, `tremolo`
//! - Output (19): `width`, `mix`
//!
//! Slots 8..11 are unused.
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lag::SurgeLag;
use crate::local_bb::lipol::{Lipol, LipolSse};
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use crate::local_bb::quadrature::SurgeQuadrOsc;
use crate::local_bb::waveshapers::{WsState, WsTables, Wst};
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;
use symp_riptide_core::consts::{BLOCK_SIZE, FIRIPOL_M, FIRIPOL_N, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 4] = [
    ("Speaker", 1),
    ("Amp", 7),
    ("Modulation", 13),
    ("Output", 19),
];

pub const ROT_HORN_RATE: usize = 0;
pub const ROT_DOPPLER: usize = 1;
pub const ROT_TREMOLO: usize = 2;
pub const ROT_ROTOR_RATE: usize = 3;
pub const ROT_DRIVE: usize = 4;
pub const ROT_WAVESHAPE: usize = 5;
pub const ROT_WIDTH: usize = 6;
pub const ROT_MIX: usize = 7;
const NUM_PARAMS: usize = 8;

/// The "Model" choices, in parameter order.
pub const WAVESHAPERS: [Wst; 8] = [
    Wst::Soft,
    Wst::Hard,
    Wst::Asym,
    Wst::Sine,
    Wst::Digital,
    Wst::Ojd,
    Wst::Fwrectify,
    Wst::Fuzzsoft,
];
/// Display names for `WAVESHAPERS` (sst `wst_names`).
pub const WAVESHAPER_NAMES: [&str; 8] = [
    "Soft",
    "Hard",
    "Asymmetric",
    "Sine",
    "Digital",
    "OJD",
    "Full Wave",
    "Fuzz Soft Clip",
];

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::float("Horn Rate", -7.0, 9.0, 0.0),
    Pmd::float("Doppler", 0.0, 1.0, 0.0),
    Pmd::float("Tremolo", 0.0, 1.0, 0.0),
    Pmd::float("Rotor Rate", 0.0, 2.0, 0.0),
    Pmd::float("Drive", 0.0, 1.0, 0.0),
    Pmd::int("Model", 0.0, 7.0, 0.0),
    Pmd::float("Width", -24.0, 24.0, 0.0),
    Pmd::float("Mix", 0.0, 1.0, 0.33),
];

const MAX_DELAY_LENGTH: usize = 1 << 18;

pub struct RotarySpeakerEffect {
    width_s: LipolSse<BLOCK_SIZE, false>,
    mix: LipolSse<BLOCK_SIZE, false>,
    ws_state: WsState,
    ws_tables: Box<WsTables>,
    buffer: Vec<f32>,
    wpos: i32,
    xover: BiquadFilter,
    lowbass: BiquadFilter,
    lfo: SurgeQuadrOsc,
    lf_lfo: SurgeQuadrOsc,
    d_l: Lipol<true>,
    d_r: Lipol<true>,
    hornamp: [Lipol<true>; 2],
    drive: SurgeLag<f32, true>,
    ringout: i32,
    needs_init: bool,
}

impl RotarySpeakerEffect {
    pub fn new(_s: &Storage) -> Self {
        RotarySpeakerEffect {
            width_s: LipolSse::new(),
            mix: LipolSse::new(),
            ws_state: WsState::default(),
            ws_tables: WsTables::new(),
            buffer: vec![0.0; MAX_DELAY_LENGTH],
            wpos: 0,
            xover: BiquadFilter::new(),
            lowbass: BiquadFilter::new(),
            lfo: SurgeQuadrOsc::new(),
            lf_lfo: SurgeQuadrOsc::new(),
            d_l: Lipol::new(BLOCK_SIZE),
            d_r: Lipol::new(BLOCK_SIZE),
            hornamp: [Lipol::new(BLOCK_SIZE); 2],
            drive: SurgeLag::new(),
            ringout: 10000000,
            needs_init: false,
        }
    }

    fn initialize(&mut self, s: &Storage, v: &Vals) {
        self.buffer.iter_mut().for_each(|x| *x = 0.0);
        self.wpos = 0;
        self.xover.suspend();
        self.lowbass.suspend();
        self.xover
            .coeff_lp2b(BiquadFilter::calc_omega(s, 0.862496f32 as f64), 0.707); // 800 Hz
        self.lowbass
            .coeff_lp2b(BiquadFilter::calc_omega(s, -1.14f32 as f64), 0.707); // 200 Hz
        self.setvars(s, v, true);
        self.needs_init = false;
    }

    fn setvars(&mut self, s: &Storage, v: &Vals, init: bool) {
        self.drive.new_value(v.f(ROT_DRIVE));
        self.width_s
            .set_target_smoothed(s.db_to_linear(v.f(ROT_WIDTH)));
        self.mix.set_target_smoothed(v.f(ROT_MIX));
        if init {
            self.drive.instantize();
            self.width_s.instantize();
            self.mix.instantize();
            self.ws_state.r = [0.0; 4];
        }
    }

    fn horn_rate_pow(s: &Storage, v: &Vals) -> f64 {
        let frate = v.f(ROT_HORN_RATE) as f64 * v.tsr(s, ROT_HORN_RATE) as f64;
        2.0f32.powf(frate as f32) as f64
    }

    fn process_only_control_impl(&mut self, s: &Storage, v: &Vals) {
        let sr = s.samplerate as f64;
        let p = Self::horn_rate_pow(s, v);
        self.lfo
            .set_rate((2.0 * PI * p * 1.0 / sr * BLOCK_SIZE as f64) as f32);
        self.lf_lfo.set_rate(
            (v.f(ROT_ROTOR_RATE) as f64 * 2.0 * PI * p * 1.0 / sr * BLOCK_SIZE as f64) as f32,
        );
        self.lfo.process();
        self.lf_lfo.process();
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        self.setvars(s, v, false);
        let sr = s.samplerate as f64;
        let p = Self::horn_rate_pow(s, v);
        self.lfo
            .set_rate((2.0 * PI * p * 1.0 / sr * BLOCK_SIZE as f64) as f32);
        self.lf_lfo
            .set_rate((v.f(ROT_ROTOR_RATE) as f64 * 2.0 * PI * p * 1.0 / sr) as f32);

        let precalc0 = -2.0 - self.lfo.i;
        let precalc1 = -1.0 - self.lfo.r;
        let precalc2 = 1.0 - self.lfo.r;
        let len_l = (precalc0 * precalc0 + precalc1 * precalc1).sqrt();
        let len_r = (precalc0 * precalc0 + precalc2 * precalc2).sqrt();
        let delay = (sr * 0.0018f32 as f64 * v.f(ROT_DOPPLER) as f64) as f32;
        self.d_l.new_value(delay * len_l);
        self.d_r.new_value(delay * len_r);
        let dotp_l = (precalc1 * self.lfo.r + precalc0 * self.lfo.i) / len_l;
        let dotp_r = (precalc2 * self.lfo.r + precalc0 * self.lfo.i) / len_r;
        let a = v.f(ROT_TREMOLO) * 0.6;
        self.hornamp[0].new_value((1.0 - a) + a * dotp_l);
        self.hornamp[1].new_value((1.0 - a) + a * dotp_r);
        self.lfo.process();

        let mut upper = [0.0f32; BLOCK_SIZE];
        let mut lower = [0.0f32; BLOCK_SIZE];
        let mut lower_sub = [0.0f32; BLOCK_SIZE];
        let mut tbuf_l = [0.0f32; BLOCK_SIZE];
        let mut tbuf_r = [0.0f32; BLOCK_SIZE];
        let mut wb_l = [0.0f32; BLOCK_SIZE];
        let mut wb_r = [0.0f32; BLOCK_SIZE];

        self.drive.new_value(v.f(ROT_DRIVE));
        let mut wsi = v.i(ROT_WAVESHAPE);
        if !(0..WAVESHAPERS.len() as i32).contains(&wsi) {
            wsi = 0;
        }
        let ws = WAVESHAPERS[wsi as usize];
        // Empirical gain tweaks. Note the upstream switch falls through from `hard` into
        // `asym`, so Hard uses Asym's numbers; kept.
        let (gain_tweak, compensate, compensate_starts_at, square_drive_comp) = match ws {
            Wst::Hard | Wst::Asym => (1.15f32, 9.0f32, 0.05f32, false),
            Wst::Sine => (4.4, 10.0, 0.0, true),
            Wst::Digital => (1.0, 4.0, 0.0, false),
            Wst::Fwrectify | Wst::Fuzzsoft => (1.0, 2.0, 0.0, false),
            _ => (1.0, 4.0, 0.18, false),
        };
        let drive_on = !v.deact(ROT_DRIVE);
        let mut gain_comp_factor = 1.0f32;
        if drive_on {
            let dv = self.drive.v;
            if dv < compensate_starts_at {
                gain_comp_factor = 1.0;
            } else if square_drive_comp {
                gain_comp_factor = 1.0 + ((dv * dv) - compensate_starts_at) * compensate;
            } else {
                gain_comp_factor = 1.0 + (dv - compensate_starts_at) * compensate;
            }
        }
        let use_sse_shaper = ws >= Wst::Sine;
        for k in 0..BLOCK_SIZE {
            let mut input;
            if drive_on {
                let dv = self.drive.v;
                let drive_factor = 1.0 + dv * dv * 15.0;
                if use_sse_shaper {
                    let inp = (0.5 * (data_l[k] as f64 + data_r[k] as f64)) as f32;
                    input = self
                        .ws_tables
                        .quad(ws, &mut self.ws_state, inp, drive_factor)
                        * gain_tweak;
                } else {
                    input = self
                        .ws_tables
                        .lookup(ws, (0.5 * (data_l[k] + data_r[k]) * drive_factor) as f64)
                        as f32
                        * gain_tweak;
                }
                input /= gain_comp_factor;
                self.drive.process();
            } else {
                input = 0.5 * (data_l[k] + data_r[k]);
            }
            upper[k] = input;
            lower[k] = input;
        }
        self.xover.process_block_mono(&mut lower);
        let mask = MAX_DELAY_LENGTH as i32 - 1;
        let s1x = &s.sinc.sinctable1x[..];
        for k in 0..BLOCK_SIZE {
            let wp = (self.wpos + k as i32) & mask;
            lower_sub[k] = lower[k];
            upper[k] -= lower[k];
            self.buffer[wp as usize] = upper[k];
            let hi = (MAX_DELAY_LENGTH - FIRIPOL_N - 1) as i32;
            let i_dtime_l = (BLOCK_SIZE as i32).max(cvt_trunc(self.d_l.v).min(hi));
            let i_dtime_r = (BLOCK_SIZE as i32).max(cvt_trunc(self.d_r.v).min(hi));
            let rp_l = self.wpos - i_dtime_l + k as i32;
            let rp_r = self.wpos - i_dtime_r + k as i32;
            let sinc_l = FIRIPOL_N as i32
                * cvt_trunc(FIRIPOL_M as f32 * ((i_dtime_l + 1) as f32 - self.d_l.v))
                    .clamp(0, FIRIPOL_M as i32 - 1);
            let sinc_r = FIRIPOL_N as i32
                * cvt_trunc(FIRIPOL_M as f32 * ((i_dtime_r + 1) as f32 - self.d_r.v))
                    .clamp(0, FIRIPOL_M as i32 - 1);
            let mut tl = 0.0f32;
            let mut tr = 0.0f32;
            for i in 0..FIRIPOL_N as i32 {
                tl += self.buffer[((rp_l - i) & mask) as usize]
                    * s1x[(sinc_l + FIRIPOL_N as i32 - i) as usize];
                tr += self.buffer[((rp_r - i) & mask) as usize]
                    * s1x[(sinc_r + FIRIPOL_N as i32 - i) as usize];
            }
            tbuf_l[k] = tl;
            tbuf_r[k] = tr;
            self.d_l.process();
            self.d_r.process();
        }
        self.lowbass.process_block_mono(&mut lower_sub);
        for k in 0..BLOCK_SIZE {
            lower[k] -= lower_sub[k];
            let bass = lower_sub[k] + lower[k] * (self.lf_lfo.r * 0.6 + 0.3);
            wb_l[k] = self.hornamp[0].v * tbuf_l[k] + bass;
            wb_r[k] = self.hornamp[1].v * tbuf_r[k] + bass;
            self.lf_lfo.process();
            self.hornamp[0].process();
            self.hornamp[1].process();
        }
        apply_stereo_width(&mut wb_l, &mut wb_r, &self.width_s);
        self.mix.fade_2_blocks_inplace(data_l, &wb_l, data_r, &wb_r);
        self.wpos = (self.wpos + BLOCK_SIZE as i32) & mask;
    }
}

impl EffectStatics for RotarySpeakerEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type(&mut p[ROT_HORN_RATE], Ct::lforate, "Horn Rate");
        set_type(&mut p[ROT_ROTOR_RATE], Ct::percent200, "Rotor Rate");
        set_type(&mut p[ROT_DRIVE], Ct::rotarydrive, "Drive");
        set_type(&mut p[ROT_WAVESHAPE], Ct::distortion_waveshape, "Model");
        set_type(&mut p[ROT_DOPPLER], Ct::percent, "Doppler");
        set_type(&mut p[ROT_TREMOLO], Ct::percent, "Tremolo");
        set_type(&mut p[ROT_WIDTH], Ct::decibel_narrow, "Width");
        set_type(&mut p[ROT_MIX], Ct::percent, "Mix");
        // Upstream sets 0.7 here, then configureControlsFromFXMetadata overwrites it with the
        // metadata default (0); kept.
        p[ROT_ROTOR_RATE].val_default.f = 0.7;
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        adapter_init_default_values(p, &PMD);
    }
    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], rev: i32, _c: i32) {
        if rev <= 12 {
            p[ROT_ROTOR_RATE].val.f = 0.7;
            p[ROT_DRIVE].val.f = 0.0;
            p[ROT_DRIVE].deactivated = true;
            p[ROT_WAVESHAPE].val.i = 0;
            p[ROT_WIDTH].val.f = 1.0;
            p[ROT_MIX].val.f = 1.0;
        }
    }
}

impl Effect for RotarySpeakerEffect {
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
    fn process_only_control(&mut self, ctx: &FxCtx) {
        let v = Vals::from_ctx(ctx);
        self.process_only_control_impl(ctx.storage, &v);
    }
    fn suspend(&mut self) {
        self.needs_init = true;
    }
    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        let v = Vals::from_ctx(ctx);
        self.initialize(ctx.storage, &v);
    }
    fn get_ringout_decay(&self) -> i32 {
        1000
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
