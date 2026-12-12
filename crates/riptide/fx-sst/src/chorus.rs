// SPDX-License-Identifier: GPL-3.0-or-later
//! Chorus. Port of Surge's `ChorusEffect.h` / `ChorusEffectImpl.h` (`ChorusEffect<4>`; Surge XT,
//! Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio),
//! GPL-3.0-or-later. (sst-effects' `Chorus.h` is an empty placeholder; Surge keeps the DSP.)
//!
//! Parameter groups:
//! - Modulation (1): `rate`, `depth`
//! - Delay (7): `time`, `feedback`
//! - EQ (13): `lowcut`, `highcut`
//! - Output (19): `mix`, `width`
//!
//! `time` and `rate` are temposyncable; `lowcut` / `highcut` can be deactivated.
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
pub const GROUP_LABELS: [(&str, i32); 4] =
    [("Modulation", 1), ("Delay", 7), ("EQ", 13), ("Output", 19)];

pub const CH_TIME: usize = 0;
pub const CH_RATE: usize = 1;
pub const CH_DEPTH: usize = 2;
pub const CH_FEEDBACK: usize = 3;
pub const CH_LOWCUT: usize = 4;
pub const CH_HIGHCUT: usize = 5;
pub const CH_MIX: usize = 6;
pub const CH_WIDTH: usize = 7;

const V: usize = 4;
const MAX_DELAY_LENGTH: usize = 1 << 18;

pub struct ChorusEffect {
    feedback: LipolSse<BLOCK_SIZE, false>,
    mix: LipolSse<BLOCK_SIZE, false>,
    width: LipolSse<BLOCK_SIZE, false>,
    voicepan: [[f32; 2]; V],
    buffer: Vec<f32>,
    time: [SurgeLag<f32, true>; V],
    envf: f32,
    wpos: usize,
    lp: BiquadFilter,
    hp: BiquadFilter,
    lfophase: [f64; V],
    ringout: i32,
    needs_init: bool,
}

impl ChorusEffect {
    pub fn new(_s: &Storage) -> Self {
        ChorusEffect {
            feedback: LipolSse::new(),
            mix: LipolSse::new(),
            width: LipolSse::new(),
            voicepan: [[0.0; 2]; V],
            buffer: vec![0.0; MAX_DELAY_LENGTH + FIRIPOL_N],
            time: [SurgeLag::new(); V],
            envf: 0.0,
            wpos: 0,
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            lfophase: [0.0; V],
            ringout: 10000000,
            needs_init: false,
        }
    }

    /// `ChorusEffect::init` (reads the stored values, `fxdata->p[].val`).
    fn init_impl(&mut self, s: &Storage, p: &[Parameter; N_FX_PARAMS]) {
        self.buffer.iter_mut().for_each(|x| *x = 0.0);
        self.wpos = 0;
        self.envf = 0.0;
        let gainscale = 1.0 / (V as f32).sqrt();
        for i in 0..V {
            self.time[i].set_rate(0.001);
            let mut x = i as f32;
            x /= (V - 1) as f32;
            self.lfophase[i] = x as f64;
            x = 2.0 * x - 1.0;
            self.voicepan[i][0] = ((0.5 - 0.5 * x as f64).sqrt() * gainscale as f64) as f32;
            self.voicepan[i][1] = ((0.5 + 0.5 * x as f64).sqrt() * gainscale as f64) as f32;
        }
        // setvars(true)
        self.feedback
            .set_target(0.5 * amp_to_linear(p[CH_FEEDBACK].val.f));
        self.hp.coeff_hp(
            BiquadFilter::calc_omega(s, p[CH_LOWCUT].val.f as f64 / 12.0),
            0.707,
        );
        self.lp.coeff_lp2b(
            BiquadFilter::calc_omega(s, p[CH_HIGHCUT].val.f as f64 / 12.0),
            0.707,
        );
        self.mix.set_target(p[CH_MIX].val.f);
        self.width.set_target(s.db_to_linear(p[CH_WIDTH].val.f));
        self.needs_init = false;
    }

    fn setvars(&mut self, s: &Storage, v: &Vals) {
        self.feedback
            .set_target_smoothed(0.5 * amp_to_linear(v.f(CH_FEEDBACK)));
        let rate = s.envelope_rate_linear(-v.f(CH_RATE))
            * if v.ts(CH_RATE) { s.temposyncratio } else { 1.0 };
        let tm = s.note_to_pitch_ignoring_tuning(12.0 * v.f(CH_TIME))
            * if v.ts(CH_TIME) {
                s.temposyncratio_inv
            } else {
                1.0
            };
        for i in 0..V {
            self.lfophase[i] += rate as f64;
            if self.lfophase[i] > 1.0 {
                self.lfophase[i] -= 1.0;
            }
            let lfoout =
                ((2.0 * (2.0 * self.lfophase[i] - 1.0).abs() - 1.0) * v.f(CH_DEPTH) as f64) as f32;
            self.time[i].new_value(s.samplerate * tm * (1.0 + lfoout));
        }
        self.hp.coeff_hp(
            BiquadFilter::calc_omega(s, (v.f(CH_LOWCUT) * (1.0 / 12.0)) as f64),
            0.707,
        );
        self.lp.coeff_lp2b(
            BiquadFilter::calc_omega(s, (v.f(CH_HIGHCUT) * (1.0 / 12.0)) as f64),
            0.707,
        );
        self.mix.set_target_smoothed(v.f(CH_MIX));
        self.width
            .set_target_smoothed(s.db_to_linear(v.f(CH_WIDTH)));
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        self.setvars(s, v);
        let s1x = &s.sinc.sinctable1x[..];
        let mut tl = [0.0f32; BLOCK_SIZE];
        let mut tr = [0.0f32; BLOCK_SIZE];
        let mut fbblock = [0.0f32; BLOCK_SIZE];
        for k in 0..BLOCK_SIZE {
            let mut lacc = [0.0f32; 4];
            let mut racc = [0.0f32; 4];
            for j in 0..V {
                self.time[j].process();
                let vtime = self.time[j].v;
                let i_dtime = (BLOCK_SIZE as i32)
                    .max(cvt_trunc(vtime).min((MAX_DELAY_LENGTH - FIRIPOL_N - 1) as i32));
                let rp = (((self.wpos as i32 - i_dtime + k as i32) - FIRIPOL_N as i32)
                    & (MAX_DELAY_LENGTH as i32 - 1)) as usize;
                let sinc = FIRIPOL_N
                    * clampi(
                        cvt_trunc(FIRIPOL_M as f32 * ((i_dtime + 1) as f32 - vtime)),
                        0,
                        FIRIPOL_M as i32 - 1,
                    ) as usize;
                let mut vo = [0.0f32; 4];
                for q in 0..3 {
                    for l in 0..4 {
                        let p = s1x[sinc + q * 4 + l] * self.buffer[rp + q * 4 + l];
                        vo[l] = if q == 0 { p } else { vo[l] + p };
                    }
                }
                for l in 0..4 {
                    lacc[l] += vo[l] * self.voicepan[j][0];
                    racc[l] += vo[l] * self.voicepan[j][1];
                }
            }
            tl[k] = sum_ps_to_ss(lacc);
            tr[k] = sum_ps_to_ss(racc);
        }
        if !v.deact(CH_HIGHCUT) {
            self.lp.process_block(&mut tl, &mut tr);
        }
        if !v.deact(CH_LOWCUT) {
            self.hp.process_block(&mut tl, &mut tr);
        }
        add_block(&tl, &tr, &mut fbblock);
        self.feedback.multiply_block(&mut fbblock);
        hardclip_block(&mut fbblock, 1.0);
        accumulate_from_to(data_l, &mut fbblock);
        accumulate_from_to(data_r, &mut fbblock);
        let wpos = self.wpos;
        if wpos + BLOCK_SIZE >= MAX_DELAY_LENGTH {
            for k in 0..BLOCK_SIZE {
                self.buffer[(wpos + k) & (MAX_DELAY_LENGTH - 1)] = fbblock[k];
            }
        } else {
            self.buffer[wpos..wpos + BLOCK_SIZE].copy_from_slice(&fbblock);
        }
        if wpos == 0 {
            for k in 0..FIRIPOL_N {
                self.buffer[k + MAX_DELAY_LENGTH] = self.buffer[k];
            }
        }
        apply_stereo_width(&mut tl, &mut tr, &self.width);
        self.mix.fade_2_blocks_inplace(data_l, &tl, data_r, &tr);
        self.wpos = (self.wpos + BLOCK_SIZE) & (MAX_DELAY_LENGTH - 1);
    }
}

#[inline]
fn clampi(x: i32, lo: i32, hi: i32) -> i32 {
    x.max(lo).min(hi)
}

impl EffectStatics for ChorusEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type(&mut p[CH_RATE], Ct::lforate, "Rate");
        set_type(&mut p[CH_DEPTH], Ct::percent, "Depth");
        set_type(&mut p[CH_TIME], Ct::chorusmodtime, "Time");
        set_type(&mut p[CH_FEEDBACK], Ct::percent, "Feedback");
        set_type(
            &mut p[CH_LOWCUT],
            Ct::freq_audible_deactivatable_hp,
            "Low Cut",
        );
        set_type(
            &mut p[CH_HIGHCUT],
            Ct::freq_audible_deactivatable_lp,
            "High Cut",
        );
        set_type(&mut p[CH_MIX], Ct::percent, "Mix");
        set_type(&mut p[CH_WIDTH], Ct::decibel_narrow, "Width");
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[CH_TIME].val.f = -6.0;
        p[CH_RATE].val.f = -2.0;
        p[CH_DEPTH].val.f = 0.3;
        p[CH_FEEDBACK].val.f = 0.5;
        p[CH_LOWCUT].val.f = -3.0 * 12.0;
        p[CH_LOWCUT].deactivated = false;
        p[CH_HIGHCUT].val.f = 3.0 * 12.0;
        p[CH_HIGHCUT].deactivated = false;
        p[CH_MIX].val.f = 1.0;
        p[CH_WIDTH].val.f = 0.0;
    }
    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], rev: i32, _c: i32) {
        if rev <= 15 {
            p[CH_LOWCUT].deactivated = false;
            p[CH_HIGHCUT].deactivated = false;
        }
    }
}

impl Effect for ChorusEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.init_impl(ctx.storage, ctx.fx.params);
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        if self.needs_init {
            self.init_impl(ctx.storage, ctx.fx.params);
        }
        let v = Vals::from_ctx(ctx);
        self.process_block(ctx.storage, &v, l, r);
    }
    fn suspend(&mut self) {
        self.needs_init = true;
    }
    fn get_ringout_decay(&self) -> i32 {
        // Surge's base Effect::get_ringout_decay
        -1
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
