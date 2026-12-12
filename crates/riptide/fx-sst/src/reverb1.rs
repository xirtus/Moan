// SPDX-License-Identifier: GPL-3.0-or-later
//! Reverb 1. Port of sst-effects `Reverb1.h` (Copyright 2018-2026 the Surge Synth Team; the
//! algorithm dates from Surge 1, 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later,
//! as wired by Surge's `Reverb1Effect.cpp/.h`.
//!
//! Parameter groups:
//! - Pre-Delay (1): `predelay` (temposyncable)
//! - Reverb (5): `shape`, `roomsize`, `decaytime`, `damping`
//! - EQ (15): `lowcut`, `freq1`, `gain1`, `highcut` (low / high cut can be deactivated)
//! - Output (25): `mix`, `width`
//!
//! `predelay`, `shape` and `roomsize` are not modulateable. Slot 11 is unused.
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lipol::LipolSse;
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use alloc::vec;
use alloc::vec::Vec;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 4] =
    [("Pre-Delay", 1), ("Reverb", 5), ("EQ", 15), ("Output", 25)];

pub const REV1_PREDELAY: usize = 0;
pub const REV1_SHAPE: usize = 1;
pub const REV1_ROOMSIZE: usize = 2;
pub const REV1_DECAYTIME: usize = 3;
pub const REV1_DAMPING: usize = 4;
pub const REV1_LOWCUT: usize = 5;
pub const REV1_FREQ1: usize = 6;
pub const REV1_GAIN1: usize = 7;
pub const REV1_HIGHCUT: usize = 8;
pub const REV1_MIX: usize = 9;
pub const REV1_WIDTH: usize = 10;
const NUM_PARAMS: usize = 11;

const REVBITS: usize = 15;
const MAX_REV_DLY: usize = 1 << REVBITS;
const REV_TAP_BITS: usize = 4;
const REV_TAPS: usize = 1 << REV_TAP_BITS;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::float("Pre-Delay", -8.0, 5.0, -4.0),
    Pmd::int("Room Shape", 0.0, 3.0, 0.0),
    Pmd::float("Size", 0.0, 1.0, 0.5),
    Pmd::float("Decay Time", -4.0, 6.0, 1.0),
    Pmd::float("HF Damping", 0.0, 1.0, 0.2),
    Pmd::float("Low Cut", -60.0, 70.0, -24.0),
    Pmd::float("Peak Freq", -60.0, 70.0, 0.0),
    Pmd::float("Peak Gain", -48.0, 48.0, 0.0),
    Pmd::float("High Cut", -60.0, 70.0, 70.0),
    Pmd::float("Mix", 0.0, 1.0, 0.5),
    Pmd::float("Width", -24.0, 24.0, 0.0),
];

const PRESETS: [[i32; 16]; 4] = [
    [
        1339934, 962710, 1004427, 1103966, 1198575, 1743348, 1033425, 933313, 949407, 1402754,
        1379894, 1225304, 1135598, 1402107, 956152, 1137737,
    ],
    [
        1265607, 844703, 856159, 1406425, 786608, 1163557, 1091206, 1129434, 1270379, 896997,
        1415393, 782808, 868582, 1234463, 1000336, 968299,
    ],
    [
        1293101, 1334867, 1178781, 1850949, 1663760, 1982922, 1211021, 1824481, 1520266, 1351822,
        1102711, 1513696, 1057618, 1671799, 1406360, 1170468,
    ],
    [
        1833435, 2462309, 2711583, 2219764, 1664194, 2109157, 1626137, 1434473, 2271242, 1621375,
        1831218, 2640903, 1577737, 1871624, 2439164, 1427343,
    ],
];

pub struct Reverb1Effect {
    delay_pan_l: [f32; REV_TAPS],
    delay_pan_r: [f32; REV_TAPS],
    delay_fb: [f32; REV_TAPS],
    delay: Vec<f32>,
    out_tap: [f32; REV_TAPS],
    predelay: Vec<f32>,
    delay_time: [i32; REV_TAPS],
    mix: LipolSse<BLOCK_SIZE, false>,
    width_s: LipolSse<BLOCK_SIZE, false>,
    delay_pos: i32,
    modphase: f64,
    shape: i32,
    lastf: [f32; NUM_PARAMS],
    band1: BiquadFilter,
    locut: BiquadFilter,
    hicut: BiquadFilter,
    ringout_time: i32,
    b: i32,
    db60: f32,
    ringout: i32,
    needs_init: bool,
}

impl Reverb1Effect {
    pub fn new(_s: &Storage) -> Self {
        Reverb1Effect {
            delay_pan_l: [0.0; REV_TAPS],
            delay_pan_r: [0.0; REV_TAPS],
            delay_fb: [0.0; REV_TAPS],
            delay: vec![0.0; REV_TAPS * MAX_REV_DLY],
            out_tap: [0.0; REV_TAPS],
            predelay: vec![0.0; MAX_REV_DLY],
            delay_time: [0; REV_TAPS],
            mix: LipolSse::new(),
            width_s: LipolSse::new(),
            delay_pos: 0,
            modphase: 0.0,
            shape: 0,
            lastf: [0.0; NUM_PARAMS],
            band1: BiquadFilter::new(),
            locut: BiquadFilter::new(),
            hicut: BiquadFilter::new(),
            ringout_time: 10000000,
            b: 0,
            db60: 10.0f32.powf(0.05 * -60.0),
            ringout: 10000000,
            needs_init: false,
        }
    }

    fn clear_buffers(&mut self) {
        self.predelay.iter_mut().for_each(|x| *x = 0.0);
        self.delay.iter_mut().for_each(|x| *x = 0.0);
    }

    fn loadpreset(&mut self, s: &Storage, v: &Vals, id: i32) {
        if self.shape != id {
            self.clear_buffers();
        }
        self.shape = id;
        if (0..4).contains(&id) {
            self.delay_time = PRESETS[id as usize];
        }
        let rs = (2.0f32 * v.f(REV1_ROOMSIZE)) as f32;
        for t in 0..REV_TAPS {
            self.delay_time[t] = cvt_trunc(rs * self.delay_time[t] as f32);
        }
        self.lastf[REV1_ROOMSIZE] = v.f(REV1_ROOMSIZE);
        self.update_rtime(s, v);
    }

    fn update_rtime(&mut self, s: &Storage, v: &Vals) {
        let sr = s.samplerate as f64;
        let mut max_dt = 0;
        let p2 = 2.0f32.powf(v.f(REV1_DECAYTIME));
        for t in 0..REV_TAPS {
            let e = self.delay_time[t] as f64 / (256.0f32 as f64 * sr * p2 as f64);
            self.delay_fb[t] = self.db60.powf(e as f32);
            max_dt = max_dt.max(self.delay_time[t]);
        }
        self.lastf[REV1_DECAYTIME] = v.f(REV1_DECAYTIME);
        let t = (1.0f32 / BLOCK_SIZE as f32) as f64
            * (((max_dt >> 8) as f32) as f64 + sr * p2 as f64 * 2.0);
        self.ringout_time = cvt_trunc(t as f32);
    }

    fn initialize(&mut self, s: &Storage, v: &Vals) {
        self.band1.coeff_peak_eq(
            s,
            BiquadFilter::calc_omega(s, (v.f(REV1_FREQ1) / 12.0) as f64),
            2.0,
            v.f(REV1_GAIN1) as f64,
        );
        self.locut.coeff_hp(
            BiquadFilter::calc_omega(s, (v.f(REV1_LOWCUT) / 12.0) as f64),
            0.5,
        );
        self.hicut.coeff_lp2b(
            BiquadFilter::calc_omega(s, (v.f(REV1_HIGHCUT) / 12.0) as f64),
            0.5,
        );
        self.band1.coeff_instantize();
        self.locut.coeff_instantize();
        self.hicut.coeff_instantize();
        self.band1.suspend();
        self.locut.suspend();
        self.hicut.suspend();
        self.ringout_time = 10000000;
        self.b = 0;
        self.loadpreset(s, v, 0);
        self.modphase = 0.0;
        let sh = self.shape;
        self.loadpreset(s, v, sh);
        self.mix.set_target(1.0);
        self.mix.instantize();
        self.width_s.set_target(1.0);
        self.width_s.instantize();
        for t in 0..REV_TAPS {
            let x = t as f32 / (REV_TAPS as f32 - 1.0);
            let xbp = -1.0 + 2.0 * x;
            self.out_tap[t] = 0.0;
            self.delay_pan_l[t] = (0.5 - 0.495 * xbp as f64).sqrt() as f32;
            self.delay_pan_r[t] = (0.5 + 0.495 * xbp as f64).sqrt() as f32;
        }
        self.delay_pos = 0;
        self.clear_buffers();
        self.needs_init = false;
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        let mut wet_l = [0.0f32; BLOCK_SIZE];
        let mut wet_r = [0.0f32; BLOCK_SIZE];
        if v.i(REV1_SHAPE) != self.shape {
            self.loadpreset(s, v, v.i(REV1_SHAPE));
        }
        if self.b == 0 && (v.f(REV1_ROOMSIZE) - self.lastf[REV1_ROOMSIZE]).abs() > 0.001 {
            let sh = self.shape;
            self.loadpreset(s, v, sh);
        }
        if (v.f(REV1_DECAYTIME) - self.lastf[REV1_DECAYTIME]).abs() > 0.001 {
            self.update_rtime(s, v);
        }
        if self.b == 0 {
            self.band1.coeff_peak_eq(
                s,
                BiquadFilter::calc_omega(s, (v.f(REV1_FREQ1) * (1.0 / 12.0)) as f64),
                2.0,
                v.f(REV1_GAIN1) as f64,
            );
            self.locut.coeff_hp(
                BiquadFilter::calc_omega(s, (v.f(REV1_LOWCUT) * (1.0 / 12.0)) as f64),
                0.5,
            );
            self.hicut.coeff_lp2b(
                BiquadFilter::calc_omega(s, (v.f(REV1_HIGHCUT) * (1.0 / 12.0)) as f64),
                0.5,
            );
        }
        self.b = (self.b + 1) & 31;
        self.mix.set_target_smoothed(v.f(REV1_MIX));
        self.width_s
            .set_target_smoothed(s.db_to_linear(v.f(REV1_WIDTH)));
        let pdtime = cvt_trunc(
            (cvt_trunc(s.samplerate) as f32)
                * s.note_to_pitch_ignoring_tuning(12.0 * v.f(REV1_PREDELAY))
                * v.tsr(s, REV1_PREDELAY),
        );
        let dv = v.f(REV1_DAMPING).clamp(0.01, 0.99);
        let damp = dv;
        let damp_m1 = 1.0 - damp;
        let mask = MAX_REV_DLY as i32 - 1;
        for k in 0..BLOCK_SIZE {
            for t in 0..REV_TAPS {
                let dp = self.delay_pos - (self.delay_time[t] >> 8);
                let nv = self.delay[t + (((dp & mask) as usize) << REV_TAP_BITS)];
                self.out_tap[t] = self.out_tap[t] * damp + nv * damp_m1;
            }
            let o = &self.out_tap;
            let fb4 = [
                (o[0] + o[4]) + (o[8] + o[12]),
                (o[1] + o[5]) + (o[9] + o[13]),
                (o[2] + o[6]) + (o[10] + o[14]),
                (o[3] + o[7]) + (o[11] + o[15]),
            ];
            let mut fb = sum_ps_to_ss(fb4);
            let ca = -(2.0f32) / REV_TAPS as f32;
            fb = ca * fb + self.predelay[((self.delay_pos - pdtime) & mask) as usize];
            self.delay_pos = (self.delay_pos + 1) & mask;
            self.predelay[self.delay_pos as usize] = 0.5 * (data_l[k] + data_r[k]);
            let mut lacc = [0.0f32; 4];
            let mut racc = [0.0f32; 4];
            let base = (self.delay_pos as usize) << REV_TAP_BITS;
            for t in 0..REV_TAPS {
                let ot = self.out_tap[t];
                self.delay[base + t] = self.delay_fb[t] * (fb + ot);
                lacc[t & 3] += ot * self.delay_pan_l[t];
                racc[t & 3] += ot * self.delay_pan_r[t];
            }
            wet_l[k] = sum_ps_to_ss(lacc);
            wet_r[k] = sum_ps_to_ss(racc);
        }
        if !v.deact(REV1_LOWCUT) {
            self.locut.process_block(&mut wet_l, &mut wet_r);
        }
        self.band1.process_block(&mut wet_l, &mut wet_r);
        if !v.deact(REV1_HIGHCUT) {
            self.hicut.process_block(&mut wet_l, &mut wet_r);
        }
        apply_stereo_width(&mut wet_l, &mut wet_r, &self.width_s);
        self.mix
            .fade_2_blocks_inplace(data_l, &wet_l, data_r, &wet_r);
    }
}

impl EffectStatics for Reverb1Effect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type_keep_label(&mut p[REV1_PREDELAY], Ct::envtime);
        p[REV1_PREDELAY].modulateable = false;
        set_type_keep_label(&mut p[REV1_SHAPE], Ct::reverbshape);
        p[REV1_SHAPE].modulateable = false;
        set_type_keep_label(&mut p[REV1_ROOMSIZE], Ct::percent);
        p[REV1_ROOMSIZE].modulateable = false;
        set_type_keep_label(&mut p[REV1_DECAYTIME], Ct::reverbtime);
        set_type_keep_label(&mut p[REV1_DAMPING], Ct::percent);
        set_type_keep_label(&mut p[REV1_LOWCUT], Ct::freq_audible_deactivatable_hp);
        set_type_keep_label(&mut p[REV1_FREQ1], Ct::freq_audible);
        set_type_keep_label(&mut p[REV1_GAIN1], Ct::decibel);
        set_type_keep_label(&mut p[REV1_HIGHCUT], Ct::freq_audible_deactivatable_lp);
        set_type_keep_label(&mut p[REV1_MIX], Ct::percent);
        set_type_keep_label(&mut p[REV1_WIDTH], Ct::decibel_narrow);
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[REV1_PREDELAY].val.f = -4.0;
        p[REV1_SHAPE].val.i = 0;
        p[REV1_DECAYTIME].val.f = 1.0;
        p[REV1_ROOMSIZE].val.f = 0.5;
        p[REV1_DAMPING].val.f = 0.2;
        p[REV1_FREQ1].val.f = 0.0;
        p[REV1_GAIN1].val.f = 0.0;
        p[REV1_LOWCUT].val.f = -24.0;
        p[REV1_LOWCUT].deactivated = false;
        p[REV1_HIGHCUT].val.f = 72.0;
        p[REV1_HIGHCUT].deactivated = false;
        p[REV1_MIX].val.f = 0.5;
        p[REV1_WIDTH].val.f = 0.0;
    }
    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], rev: i32, _c: i32) {
        if rev <= 15 {
            p[REV1_LOWCUT].deactivated = false;
            p[REV1_HIGHCUT].deactivated = false;
        }
    }
}

impl Effect for Reverb1Effect {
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
        self.ringout_time
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
