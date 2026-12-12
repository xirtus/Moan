// SPDX-License-Identifier: GPL-3.0-or-later
//! Reverb 2. Port of sst-effects `Reverb2.h` (Copyright 2018-2026 the Surge Synth Team and
//! various authors, GPL-3.0-or-later) as wired by Surge's `Reverb2Effect.cpp/.h`.
//!
//! Parameter groups:
//! - Pre-Delay (1): `predelay` (temposyncable)
//! - Reverb (5): `room_size`, `decay_time`, `diffusion`, `buildup`, `modulation`
//! - EQ (17): `lf_damping`, `hf_damping`
//! - Output (23): `width`, `mix`
//!
//! Slots 10 and 11 are unused. Defaults come from the sst metadata (the adapter's
//! `init_default_values`).
use crate::local_bb::lipol::{Lipol, LipolSse};
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use crate::local_bb::quadrature::SurgeQuadrOsc;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 4] =
    [("Pre-Delay", 1), ("Reverb", 5), ("EQ", 17), ("Output", 23)];

pub const REV2_PREDELAY: usize = 0;
pub const REV2_ROOM_SIZE: usize = 1;
pub const REV2_DECAY_TIME: usize = 2;
pub const REV2_DIFFUSION: usize = 3;
pub const REV2_BUILDUP: usize = 4;
pub const REV2_MODULATION: usize = 5;
pub const REV2_LF_DAMPING: usize = 6;
pub const REV2_HF_DAMPING: usize = 7;
pub const REV2_WIDTH: usize = 8;
pub const REV2_MIX: usize = 9;
const NUM_PARAMS: usize = 10;

const NUM_BLOCKS: usize = 4;
const NUM_INPUT_ALLPASSES: usize = 4;
const NUM_ALLPASSES_PER_BLOCK: usize = 2;
const MAX_ALLPASS_LEN: usize = 16384 * 8;
const MAX_DELAY_LEN: usize = 16384 * 8;
const DELAY_LEN_MASK: i32 = MAX_DELAY_LEN as i32 - 1;
const DELAY_SUBSAMPLE_BITS: i32 = 8;
const DELAY_SUBSAMPLE_RANGE: i32 = 1 << DELAY_SUBSAMPLE_BITS;
const PREDELAY_BUFFER_SIZE: i32 = 48000 * 8 * 4;
const PREDELAY_BUFFER_SIZE_LIMIT: i32 = 48000 * 8 * 3;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::float("Pre-Delay", -8.0, 1.0, -4.0),
    Pmd::float("Room Size", -1.0, 1.0, 0.0),
    Pmd::float("Decay Time", -4.0, 6.0, 0.75),
    Pmd::float("Diffusion", 0.0, 1.0, 1.0),
    Pmd::float("Buildup", 0.0, 1.0, 1.0),
    Pmd::float("Modulation", 0.0, 1.0, 0.5),
    Pmd::float("LF Damping", 0.0, 1.0, 0.2),
    Pmd::float("HF Damping", 0.0, 1.0, 0.2),
    Pmd::float("Width", -24.0, 24.0, 0.0),
    Pmd::float("Mix", 0.0, 1.0, 0.33),
];

struct Allpass {
    len: i32,
    k: i32,
    data: Vec<f32>,
}
impl Allpass {
    fn new() -> Self {
        Allpass {
            len: 1,
            k: 0,
            data: vec![0.0; MAX_ALLPASS_LEN],
        }
    }
    fn set_len(&mut self, len: i32) {
        self.len = len.clamp(0, MAX_ALLPASS_LEN as i32 - 1);
    }
    #[inline]
    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        self.k += 1;
        if self.k >= self.len {
            self.k = 0;
        }
        let d = self.data[self.k as usize];
        let delay_in = input - coeff * d;
        let result = d + coeff * delay_in;
        self.data[self.k as usize] = delay_in;
        result
    }
}

struct DelayLine {
    len: i32,
    k: i32,
    data: Vec<f32>,
}
impl DelayLine {
    fn new() -> Self {
        DelayLine {
            len: 1,
            k: 0,
            data: vec![0.0; MAX_DELAY_LEN],
        }
    }
    fn set_len(&mut self, len: i32) {
        self.len = len.clamp(0, MAX_DELAY_LEN as i32 - 1);
    }
    #[inline]
    fn process(&mut self, input: f32, tap1: i32, tap2: i32, modulation: i32) -> (f32, f32, f32) {
        self.k = (self.k + 1) & DELAY_LEN_MASK;
        let t1 = self.data[((self.k - tap1) & DELAY_LEN_MASK) as usize];
        let t2 = self.data[((self.k - tap2) & DELAY_LEN_MASK) as usize];
        let mi = modulation >> DELAY_SUBSAMPLE_BITS;
        let mf1 = modulation & (DELAY_SUBSAMPLE_RANGE - 1);
        let mf2 = DELAY_SUBSAMPLE_RANGE - mf1;
        let d1 = self.data[((self.k - self.len + mi + 1) & DELAY_LEN_MASK) as usize];
        let d2 = self.data[((self.k - self.len + mi) & DELAY_LEN_MASK) as usize];
        let multiplier = 1.0f32 / DELAY_SUBSAMPLE_RANGE as f32;
        let result = (d1 * mf1 as f32 + d2 * mf2 as f32) * multiplier;
        self.data[self.k as usize] = input;
        (result, t1, t2)
    }
}

struct Predelay {
    k: i32,
    data: Vec<f32>,
}
impl Predelay {
    #[inline]
    fn process(&mut self, input: f32, tap: i32) -> f32 {
        self.k += 1;
        if self.k == PREDELAY_BUFFER_SIZE {
            self.k = 0;
        }
        let mut p = self.k - tap;
        while p < 0 {
            p += PREDELAY_BUFFER_SIZE;
        }
        let res = self.data[p as usize];
        self.data[self.k as usize] = input;
        res
    }
}

#[derive(Clone, Copy, Default)]
struct OnePole {
    a0: f32,
}
impl OnePole {
    #[inline]
    fn lowpass(&mut self, x: f32, c0: f32) -> f32 {
        self.a0 = self.a0 * c0 + x * (1.0 - c0);
        self.a0
    }
    #[inline]
    fn highpass(&mut self, x: f32, c0: f32) -> f32 {
        self.a0 = self.a0 * (1.0 - c0) + x * c0;
        x - self.a0
    }
}

pub struct Reverb2Effect {
    ringout_time: i32,
    input_allpass: Vec<Allpass>,
    allpass: Vec<[Allpass; NUM_ALLPASSES_PER_BLOCK]>,
    hf_damper: [OnePole; NUM_BLOCKS],
    lf_damper: [OnePole; NUM_BLOCKS],
    delay: Vec<DelayLine>,
    predelay: Predelay,
    tap_time_l: [i32; NUM_BLOCKS],
    tap_time_r: [i32; NUM_BLOCKS],
    tap_gain_l: [f32; NUM_BLOCKS],
    tap_gain_r: [f32; NUM_BLOCKS],
    state: f32,
    decay_multiply: Lipol<true>,
    diffusion: Lipol<true>,
    buildup: Lipol<true>,
    hf_damp_coefficent: Lipol<true>,
    lf_damp_coefficent: Lipol<true>,
    modulation: Lipol<true>,
    lfo: SurgeQuadrOsc,
    last_decay_time: f32,
    width_s: LipolSse<BLOCK_SIZE, false>,
    mix: LipolSse<BLOCK_SIZE, false>,
    ringout: i32,
}

#[inline]
fn ms_to_samples(ms: f32, scale: f32, samplerate: f32) -> i32 {
    let a = samplerate * ms * 0.001;
    let b = a * scale;
    cvt_trunc(b)
}

impl Reverb2Effect {
    pub fn new(_s: &Storage) -> Self {
        Reverb2Effect {
            // Uninitialised upstream until the first block; Surge's base default is used here.
            ringout_time: 10000000,
            input_allpass: (0..NUM_INPUT_ALLPASSES).map(|_| Allpass::new()).collect(),
            allpass: (0..NUM_BLOCKS)
                .map(|_| [Allpass::new(), Allpass::new()])
                .collect(),
            hf_damper: [OnePole::default(); NUM_BLOCKS],
            lf_damper: [OnePole::default(); NUM_BLOCKS],
            delay: (0..NUM_BLOCKS).map(|_| DelayLine::new()).collect(),
            predelay: Predelay {
                k: 0,
                data: vec![0.0; PREDELAY_BUFFER_SIZE as usize],
            },
            tap_time_l: [0; NUM_BLOCKS],
            tap_time_r: [0; NUM_BLOCKS],
            tap_gain_l: [0.0; NUM_BLOCKS],
            tap_gain_r: [0.0; NUM_BLOCKS],
            state: 0.0,
            decay_multiply: Lipol::new(BLOCK_SIZE),
            diffusion: Lipol::new(BLOCK_SIZE),
            buildup: Lipol::new(BLOCK_SIZE),
            hf_damp_coefficent: Lipol::new(BLOCK_SIZE),
            lf_damp_coefficent: Lipol::new(BLOCK_SIZE),
            modulation: Lipol::new(BLOCK_SIZE),
            lfo: SurgeQuadrOsc::new(),
            last_decay_time: -1.0,
            width_s: LipolSse::new(),
            mix: LipolSse::new(),
            ringout: 10000000,
        }
    }

    fn update_rtime(&mut self, s: &Storage, v: &Vals) {
        let ts = v.tsr(s, REV2_PREDELAY);
        let pdlyt = 0.1f32.max(2.0f32.powf(v.f(REV2_PREDELAY)) * ts) * 2.0;
        let dcyt = 1.0f32.max(2.0f32.powf(v.f(REV2_DECAY_TIME))) * 2.0;
        let t = ((s.samplerate as f64 * (dcyt + pdlyt) as f64) / BLOCK_SIZE as f64) as f32;
        self.ringout_time = cvt_trunc(t);
    }

    fn calc_size(&mut self, s: &Storage, scale: f32) {
        let m = scale;
        let sr = s.samplerate;
        let ms = |x: f64| ms_to_samples(x as f32, m, sr);
        self.tap_time_l = [ms(80.3), ms(59.3), ms(97.7), ms(122.6)];
        self.tap_time_r = [ms(35.5), ms(101.6), ms(73.9), ms(80.3)];
        self.input_allpass[0].set_len(ms(4.76));
        self.input_allpass[1].set_len(ms(6.81));
        self.input_allpass[2].set_len(ms(10.13));
        self.input_allpass[3].set_len(ms(16.72));
        self.allpass[0][0].set_len(ms(38.2));
        self.allpass[0][1].set_len(ms(53.4));
        self.delay[0].set_len(ms(178.8));
        self.allpass[1][0].set_len(ms(44.0));
        self.allpass[1][1].set_len(ms(41.0));
        self.delay[1].set_len(ms(126.5));
        self.allpass[2][0].set_len(ms(48.3));
        self.allpass[2][1].set_len(ms(60.5));
        self.delay[2].set_len(ms(106.1));
        self.allpass[3][0].set_len(ms(38.9));
        self.allpass[3][1].set_len(ms(42.2));
        self.delay[3].set_len(ms(139.4));
    }

    /// `initialize()` = `setvars(true)`: only the tap gains and the unit size are reset; the
    /// buffers are kept (as upstream).
    fn initialize(&mut self, s: &Storage) {
        self.tap_gain_l = [1.5 / 4.0, 1.2 / 4.0, 1.0 / 4.0, 0.8 / 4.0];
        self.tap_gain_r = [1.5 / 4.0, 1.2 / 4.0, 1.0 / 4.0, 0.8 / 4.0];
        self.calc_size(s, 1.0);
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        let scale = 2.0f32.powf(1.0 * v.f(REV2_ROOM_SIZE));
        self.calc_size(s, scale);
        if (v.f(REV2_DECAY_TIME) - self.last_decay_time).abs() > 0.001 {
            self.update_rtime(s, v);
        }
        self.last_decay_time = v.f(REV2_DECAY_TIME);
        let mut wet_l = [0.0f32; BLOCK_SIZE];
        let mut wet_r = [0.0f32; BLOCK_SIZE];
        let sr = s.samplerate as f64;
        let loop_time_s = (0.5508 * scale as f64) as f32;
        let db60 = 0.001f64 as f32;
        let decay = db60.powf(loop_time_s / (4.0 * 2.0f32.powf(v.f(REV2_DECAY_TIME))));
        self.decay_multiply.new_value(decay);
        self.diffusion.new_value(0.7 * v.f(REV2_DIFFUSION));
        self.buildup.new_value(0.7 * v.f(REV2_BUILDUP));
        self.hf_damp_coefficent
            .new_value((0.8 * v.f(REV2_HF_DAMPING) as f64) as f32);
        self.lf_damp_coefficent
            .new_value((0.2 * v.f(REV2_LF_DAMPING) as f64) as f32);
        self.modulation
            .new_value((v.f(REV2_MODULATION) as f64 * sr * 0.001f32 as f64 * 5.0) as f32);
        self.width_s
            .set_target_smoothed(s.db_to_linear(v.f(REV2_WIDTH)));
        self.mix.set_target_smoothed(v.f(REV2_MIX));
        self.lfo
            .set_rate((2.0 * PI * 2.0f32.powf(-2.0) as f64 / sr) as f32);
        let pdt_raw =
            sr * 2.0f32.powf(v.f(REV2_PREDELAY)) as f64 * v.tsr_inv(s, REV2_PREDELAY) as f64;
        let pdt = cvt_trunc_f64(pdt_raw).clamp(1, PREDELAY_BUFFER_SIZE_LIMIT - 1);
        for k in 0..BLOCK_SIZE {
            let mut input = (data_l[k] + data_r[k]) * 0.5;
            input = self.predelay.process(input, pdt);
            for a in self.input_allpass.iter_mut() {
                input = a.process(input, self.diffusion.v);
            }
            let mut x = self.state;
            let mut out_l = 0.0f32;
            let mut out_r = 0.0f32;
            let lfos = [self.lfo.r, self.lfo.i, -self.lfo.r, -self.lfo.i];
            let hdc = self.hf_damp_coefficent.v.clamp(0.01, 0.99);
            let ldc = self.lf_damp_coefficent.v.clamp(0.01, 0.99);
            for b in 0..NUM_BLOCKS {
                x += input;
                for c in 0..NUM_ALLPASSES_PER_BLOCK {
                    x = self.allpass[b][c].process(x, self.buildup.v);
                }
                x = self.hf_damper[b].lowpass(x, hdc);
                x = self.lf_damper[b].highpass(x, ldc);
                let modulation =
                    cvt_trunc(self.modulation.v * lfos[b] * DELAY_SUBSAMPLE_RANGE as f32);
                let (r, tl, tr) =
                    self.delay[b].process(x, self.tap_time_l[b], self.tap_time_r[b], modulation);
                x = r;
                out_l += tl * self.tap_gain_l[b];
                out_r += tr * self.tap_gain_r[b];
                x *= self.decay_multiply.v;
            }
            wet_l[k] = out_l;
            wet_r[k] = out_r;
            self.state = x;
            self.decay_multiply.process();
            self.diffusion.process();
            self.buildup.process();
            self.hf_damp_coefficent.process();
            // (upstream never advances the LF damping interpolator)
            self.lfo.process();
            self.modulation.process();
        }
        apply_stereo_width(&mut wet_l, &mut wet_r, &self.width_s);
        self.mix
            .fade_2_blocks_inplace(data_l, &wet_l, data_r, &wet_r);
    }
}

impl EffectStatics for Reverb2Effect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type(&mut p[REV2_PREDELAY], Ct::reverbpredelaytime, "Pre-Delay");
        set_type(&mut p[REV2_ROOM_SIZE], Ct::percent_bipolar, "Room Size");
        set_type(&mut p[REV2_DECAY_TIME], Ct::reverbtime, "Decay Time");
        set_type(&mut p[REV2_DIFFUSION], Ct::percent, "Diffusion");
        set_type(&mut p[REV2_BUILDUP], Ct::percent, "Buildup");
        set_type(&mut p[REV2_MODULATION], Ct::percent, "Modulation");
        set_type(&mut p[REV2_HF_DAMPING], Ct::percent, "HF Damping");
        set_type(&mut p[REV2_LF_DAMPING], Ct::percent, "LF Damping");
        set_type(&mut p[REV2_WIDTH], Ct::decibel_narrow, "Width");
        set_type(&mut p[REV2_MIX], Ct::percent, "Mix");
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        adapter_init_default_values(p, &PMD);
    }
}

impl Effect for Reverb2Effect {
    fn init(&mut self, ctx: &FxCtx) {
        self.initialize(ctx.storage);
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        let v = Vals::from_ctx(ctx);
        self.process_block(ctx.storage, &v, l, r);
    }
    fn suspend(&mut self) {
        // initialize() only resets the tap gains and calls calc_size(1), which needs the
        // sample rate; process() recomputes the size every block, so resetting the gains is
        // equivalent here.
        self.tap_gain_l = [1.5 / 4.0, 1.2 / 4.0, 1.0 / 4.0, 0.8 / 4.0];
        self.tap_gain_r = [1.5 / 4.0, 1.2 / 4.0, 1.0 / 4.0, 0.8 / 4.0];
    }
    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.initialize(ctx.storage);
    }
    fn get_ringout_decay(&self) -> i32 {
        self.ringout_time
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
