// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/ParametricEQ3BandEffect.{h,cpp}`.
//! Copyright the Surge Synth Team; Vember Audio / Claes Johanson (pre-2018).
//!
//! Parameter groups: Band 1 (0-2), Band 2 (3-5), Band 3 (6-8), Output (9-10).
//! Dynamic deactivation (UI only): frequency/bandwidth of band n follow `gain n`'s
//! `deactivated` flag; see [`ParametricEQ3BandEffect::dynamic_deactivation_driver`].

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx, SLOWRATE, SLOWRATE_M1};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lipol::LipolPsBlock;
use crate::local_bb::misc::clamp1bp;

pub const EQ3_GAIN1: usize = 0;
pub const EQ3_FREQ1: usize = 1;
pub const EQ3_BW1: usize = 2;
pub const EQ3_GAIN2: usize = 3;
pub const EQ3_FREQ2: usize = 4;
pub const EQ3_BW2: usize = 5;
pub const EQ3_GAIN3: usize = 6;
pub const EQ3_FREQ3: usize = 7;
pub const EQ3_BW3: usize = 8;
pub const EQ3_GAIN: usize = 9;
pub const EQ3_MIX: usize = 10;

pub struct ParametricEQ3BandEffect {
    gain: LipolPsBlock,
    mix: LipolPsBlock,
    band: [BiquadFilter; 3],
    bi: usize,
    ringout: i32,
    pending_init: bool,
}

impl ParametricEQ3BandEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            gain: LipolPsBlock::new(),
            mix: LipolPsBlock::new(),
            band: [
                BiquadFilter::new(),
                BiquadFilter::new(),
                BiquadFilter::new(),
            ],
            bi: 0,
            ringout: 0,
            pending_init: false,
        };
        for b in s.band.iter_mut() {
            b.set_block_size(BLOCK_SIZE * SLOWRATE);
        }
        s.gain.set_blocksize(BLOCK_SIZE);
        s.mix.set_blocksize(BLOCK_SIZE);
        s
    }

    /// The parameter whose `deactivated` flag greys out `idx` (upstream `EQD`), if any.
    pub fn dynamic_deactivation_driver(idx: usize) -> Option<usize> {
        match idx {
            EQ3_FREQ1 | EQ3_BW1 => Some(EQ3_GAIN1),
            EQ3_FREQ2 | EQ3_BW2 => Some(EQ3_GAIN2),
            EQ3_FREQ3 | EQ3_BW3 => Some(EQ3_GAIN3),
            _ => None,
        }
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        let s = ctx.storage;
        let fx = &ctx.fx;
        for (n, b) in self.band.iter_mut().enumerate() {
            let (g, f, w) = (EQ3_GAIN1 + 3 * n, EQ3_FREQ1 + 3 * n, EQ3_BW1 + 3 * n);
            if init {
                // Set the bands to 0dB so the EQ fades in init
                let om = b.calc_omega(s, (fx.p(f).val.f * (1.0 / 12.0)) as f64);
                b.coeff_peak_eq(s, om, fx.p(w).val.f as f64, 1.0);
            } else {
                let om = b.calc_omega(s, (fx.f(f) * (1.0 / 12.0)) as f64);
                b.coeff_peak_eq(s, om, fx.f(w) as f64, fx.f(g) as f64);
            }
        }
        if init {
            for b in self.band.iter_mut() {
                b.coeff_instantize();
            }
            self.gain.set_target(1.0);
            self.mix.set_target(1.0);
            self.gain.instantize();
            self.mix.instantize();
        }
    }
}

impl Effect for ParametricEQ3BandEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.setvars(ctx, true);
        for b in self.band.iter_mut() {
            b.suspend();
        }
        self.bi = 0;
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
        if self.bi == 0 {
            self.setvars(ctx, false);
        }
        self.bi = (self.bi + 1) & SLOWRATE_M1;

        let fx = &ctx.fx;
        let mut l = *data_l;
        let mut r = *data_r;
        for (n, b) in self.band.iter_mut().enumerate() {
            if !fx.p(EQ3_GAIN1 + 3 * n).deactivated {
                b.process_block(&mut l, &mut r);
            }
        }
        self.gain
            .set_target_smoothed(ctx.storage.db_to_linear(fx.f(EQ3_GAIN)));
        self.gain.multiply_2_blocks(&mut l, &mut r);
        self.mix.set_target_smoothed(clamp1bp(fx.f(EQ3_MIX)));
        self.mix.fade_2_blocks_inplace(data_l, &l, data_r, &r);
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for ParametricEQ3BandEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        const NAMES: [[&str; 3]; 3] = [
            ["Gain 1", "Frequency 1", "Bandwidth 1"],
            ["Gain 2", "Frequency 2", "Bandwidth 2"],
            ["Gain 3", "Frequency 3", "Bandwidth 3"],
        ];
        for (n, nm) in NAMES.iter().enumerate() {
            p[EQ3_GAIN1 + 3 * n].set_type_with_label(Ct::decibel_deactivatable, nm[0]);
            p[EQ3_FREQ1 + 3 * n].set_type_with_label(Ct::freq_audible, nm[1]);
            p[EQ3_BW1 + 3 * n].set_type_with_label(Ct::bandwidth, nm[2]);
        }
        p[EQ3_GAIN].set_type_with_label(Ct::decibel, "Gain");
        p[EQ3_MIX].set_type_with_label(Ct::percent_bipolar, "Mix");
        p[EQ3_MIX].val_default.f = 1.0;
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        let freqs = [-2.5f32 * 12.0, 0.5 * 12.0, 4.5 * 12.0];
        for n in 0..3 {
            p[EQ3_GAIN1 + 3 * n].deactivated = false;
            p[EQ3_GAIN1 + 3 * n].val.f = 0.0;
            p[EQ3_FREQ1 + 3 * n].val.f = freqs[n];
            p[EQ3_BW1 + 3 * n].val.f = 2.0;
        }
        p[EQ3_GAIN].val.f = 0.0;
        p[EQ3_MIX].val.f = 1.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev <= 12 {
            p[EQ3_MIX].val.f = 1.0;
        }
        if srev <= 15 {
            p[EQ3_GAIN1].deactivated = false;
            p[EQ3_GAIN2].deactivated = false;
            p[EQ3_GAIN3].deactivated = false;
        }
    }
}
