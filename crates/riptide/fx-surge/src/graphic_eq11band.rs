// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/GraphicEQ11BandEffect.{h,cpp}`.
//! Copyright the Surge Synth Team.
//!
//! Parameter groups: Bands (0-10), Output (11).

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx, SLOWRATE, SLOWRATE_M1};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lipol::LipolPsBlock;

pub const GEQ11_GAIN: usize = 11;
pub const FREQS: [f32; 11] = [
    30.0, 60.0, 120.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 12000.0, 16000.0,
];
pub const BAND_NAMES: [&str; 11] = [
    "30 Hz", "60 Hz", "120 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "12 kHz",
    "16 kHz",
];

pub struct GraphicEQ11BandEffect {
    gain: LipolPsBlock,
    #[allow(dead_code)]
    mix: LipolPsBlock,
    band: [BiquadFilter; 11],
    bi: usize,
    ringout: i32,
    pending_init: bool,
}

impl GraphicEQ11BandEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            gain: LipolPsBlock::new(),
            mix: LipolPsBlock::new(),
            band: core::array::from_fn(|_| BiquadFilter::new()),
            bi: 0,
            ringout: 0,
            pending_init: false,
        };
        for b in s.band.iter_mut() {
            b.set_block_size(BLOCK_SIZE * SLOWRATE);
        }
        s.gain.set_blocksize(BLOCK_SIZE);
        s
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        let s = ctx.storage;
        for (i, b) in self.band.iter_mut().enumerate() {
            let om = b.calc_omega_from_hz(s, FREQS[i] as f64);
            // init: set the bands to 0dB so the EQ fades in
            let g = if init { 1.0 } else { ctx.fx.f(i) as f64 };
            b.coeff_peak_eq(s, om, 0.5, g);
        }
        if init {
            for b in self.band.iter_mut() {
                b.coeff_instantize();
            }
            self.gain.set_target(1.0);
            self.gain.instantize();
        }
    }
}

impl Effect for GraphicEQ11BandEffect {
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
        for (i, b) in self.band.iter_mut().enumerate() {
            if !ctx.fx.p(i).deactivated {
                b.process_block(data_l, data_r);
            }
        }
        self.gain
            .set_target_smoothed(ctx.storage.db_to_linear(ctx.fx.f(GEQ11_GAIN)));
        self.gain.multiply_2_blocks(data_l, data_r);
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for GraphicEQ11BandEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[GEQ11_GAIN].set_type_with_label(Ct::decibel, "Gain");
        for i in 0..GEQ11_GAIN {
            p[i].set_type_with_label(Ct::decibel_narrow_deactivatable, BAND_NAMES[i]);
        }
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        for q in p.iter_mut().take(GEQ11_GAIN) {
            q.deactivated = false;
        }
        for q in p.iter_mut().take(GEQ11_GAIN + 1) {
            q.val.f = 0.0;
        }
    }
}
