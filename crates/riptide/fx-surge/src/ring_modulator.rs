// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/RingModulatorEffect.{h,cpp}` (diode ring modulator after
//! Parker, "A simple digital model of the diode-based ring-modulator", DAFx-11).
//! Copyright the Surge Synth Team.
//!
//! Parameter groups: Carrier (0-3), Diode (4-5), EQ (6-7), Output (8).
//!
//! Upstream reads the carrier for the "audio input" shape from the synth's 2x oversampled
//! input buffer. Core only exposes the non-oversampled `Storage::audio_in`, so this effect
//! hardclips (to +-8) and upsamples it with its own half-band filter, as the synth does.

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::halfrate::HalfRateFilter;
use crate::local_bb::lipol::LipolPsBlock;
use crate::local_bb::misc::clamp01;
use crate::local_bb::sine_shapes::{fastcos, fastsin, value_from_sin_and_cos};

pub const RM_CARRIER_SHAPE: usize = 0;
pub const RM_CARRIER_FREQ: usize = 1;
pub const RM_UNISON_DETUNE: usize = 2;
pub const RM_UNISON_VOICES: usize = 3;
pub const RM_DIODE_FWDBIAS: usize = 4;
pub const RM_DIODE_LINREGION: usize = 5;
pub const RM_LOWCUT: usize = 6;
pub const RM_HIGHCUT: usize = 7;
pub const RM_MIX: usize = 8;

pub const MAX_UNISON: usize = 16;
const MIDI_0_FREQ: f64 = 8.17579891564371;

pub struct RingModulatorEffect {
    ringout_value: i32,
    phase: [f32; MAX_UNISON],
    detune_offset: [f32; MAX_UNISON],
    pan_l: [f32; MAX_UNISON],
    pan_r: [f32; MAX_UNISON],
    last_unison: i32,
    halfband_out: HalfRateFilter,
    halfband_in: HalfRateFilter,
    /// Local stand-in for the synth's input upsampler (see module docs).
    halfband_audio_in: HalfRateFilter,
    lp: BiquadFilter,
    hp: BiquadFilter,
    mix: LipolPsBlock,
    pending_init: bool,
}

/// Upstream `rmGroupDeact`: carrier frequency and unison are inactive for the audio-in shape.
pub fn dynamic_deactivation(p: &[Parameter; N_FX_PARAMS], idx: usize) -> bool {
    let is_audio_in = p[RM_CARRIER_SHAPE].val.i == p[RM_CARRIER_SHAPE].val_max.i;
    matches!(idx, RM_CARRIER_FREQ | RM_UNISON_DETUNE | RM_UNISON_VOICES) && is_audio_in
}

#[inline]
fn diode_sim(v: f32, vb: f32, vl: f32) -> f32 {
    let h = 1.0f32;
    let vl = vl.max(vb + 0.02);
    if v < vb {
        return 0.0;
    }
    if v < vl {
        let vvb = v - vb;
        return h * vvb * vvb / (2.0 * vl - 2.0 * vb);
    }
    let vlvb = vl - vb;
    h * v - h * vl + h * vlvb * vlvb / (2.0 * vl - 2.0 * vb)
}

impl RingModulatorEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            ringout_value: -1,
            phase: [0.0; MAX_UNISON],
            detune_offset: [0.0; MAX_UNISON],
            pan_l: [0.0; MAX_UNISON],
            pan_r: [0.0; MAX_UNISON],
            last_unison: -1,
            halfband_out: HalfRateFilter::new(6, true),
            halfband_in: HalfRateFilter::new(6, true),
            halfband_audio_in: HalfRateFilter::new(6, true),
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            mix: LipolPsBlock::new(),
            pending_init: false,
        };
        s.mix.set_blocksize(BLOCK_SIZE);
        s
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        if init {
            let s = ctx.storage;
            let fx = &ctx.fx;
            self.last_unison = -1;
            self.halfband_out.reset();
            self.halfband_in.reset();
            self.halfband_audio_in.reset();
            self.lp.suspend();
            self.hp.suspend();
            let om = self.hp.calc_omega(s, fx.f(RM_LOWCUT) as f64 / 12.0);
            self.hp.coeff_hp(om, 0.707);
            self.hp.coeff_instantize();
            let om = self.lp.calc_omega(s, fx.f(RM_HIGHCUT) as f64 / 12.0);
            self.lp.coeff_lp2b(om, 0.707);
            self.lp.coeff_instantize();
            self.mix.instantize();
        }
    }
}

impl Effect for RingModulatorEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.setvars(ctx, true);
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
        let s = ctx.storage;
        let fx = &ctx.fx;
        self.mix.set_target_smoothed(clamp01(fx.f(RM_MIX)));

        let mut dphase = [0.0f32; MAX_UNISON];
        let mut uni = fx.i(RM_UNISON_VOICES).max(1);
        let is_audio_in = fx.i(RM_CARRIER_SHAPE) == fx.p(RM_CARRIER_SHAPE).val_max.i;
        if is_audio_in {
            uni = 1;
        }
        let uni = (uni as usize).min(MAX_UNISON) as i32;

        // Has unison reset? If so modify settings
        if uni != self.last_unison {
            self.last_unison = uni;
            if uni == 1 {
                self.detune_offset[0] = 0.0;
                self.pan_l[0] = 1.0;
                self.pan_r[0] = 1.0;
                self.phase[0] = 0.0;
            } else {
                let unf = uni as f32;
                let detune_bias = 2.0 / (unf - 1.0);
                for u in 0..uni as usize {
                    let uf = u as f32;
                    self.phase[u] = uf * 1.0 / unf;
                    self.detune_offset[u] = -1.0 + detune_bias * uf;
                    self.pan_l[u] = uf / (unf - 1.0);
                    self.pan_r[u] = (unf - 1.0 - uf) / (unf - 1.0);
                }
            }
        }

        // gain scale based on unison
        let gscale = (0.4 + 0.6 * (1.0 / (uni as f32).sqrt()) as f64) as f32;

        let mut os = [[0.0f32; BLOCK_SIZE_OS]; 2];
        {
            let (a, b) = os.split_at_mut(1);
            self.halfband_in
                .process_block_u2(data_l, data_r, &mut a[0], &mut b[0], BLOCK_SIZE_OS);
        }
        let sri = s.dsamplerate_os_inv;
        let ub = BLOCK_SIZE_OS;

        // The synth's oversampled audio input (see module docs)
        let mut ain = [[0.0f32; BLOCK_SIZE_OS]; 2];
        {
            let mut il = s.audio_in[0];
            let mut ir = s.audio_in[1];
            for k in 0..BLOCK_SIZE {
                il[k] = il[k].clamp(-8.0, 8.0);
                ir[k] = ir[k].clamp(-8.0, 8.0);
            }
            let (a, b) = ain.split_at_mut(1);
            self.halfband_audio_in
                .process_block_u2(&il, &ir, &mut a[0], &mut b[0], BLOCK_SIZE_OS);
        }

        if !is_audio_in {
            let det = fx.p(RM_UNISON_DETUNE);
            for u in 0..uni as usize {
                // need to calc this every time since carrier freq could change
                let pitch = s.note_to_pitch(
                    fx.f(RM_CARRIER_FREQ)
                        + det.get_extended(fx.f(RM_UNISON_DETUNE) * self.detune_offset[u]),
                );
                dphase[u] = if det.absolute {
                    (pitch as f64 * sri) as f32
                } else {
                    (pitch as f64 * MIDI_0_FREQ * sri) as f32
                };
            }
        }

        let vb = fx.f(RM_DIODE_FWDBIAS);
        let vl = fx.f(RM_DIODE_LINREGION);
        let shape = fx.i(RM_CARRIER_SHAPE);

        for i in 0..ub {
            let mut res_l = 0.0f32;
            let mut res_r = 0.0f32;
            for u in 0..uni as usize {
                let mut vc = [0.0f32; 2];
                if is_audio_in {
                    vc[0] = (ain[0][i] as f64 * 2.0) as f32;
                    vc[1] = (ain[1][i] as f64 * 2.0) as f32;
                } else {
                    let arg = (2.0 * core::f64::consts::PI * (self.phase[u] as f64 - 0.5)) as f32;
                    vc[0] = value_from_sin_and_cos(fastsin(arg), fastcos(arg), shape);
                    vc[1] = vc[0];
                    self.phase[u] += dphase[u];
                    if self.phase[u] > 1.0 {
                        self.phase[u] -= (self.phase[u] as i32) as f32;
                    }
                }
                for c in 0..2 {
                    let vin = os[c][i] as f64;
                    let a = (0.5 * vin + vc[c] as f64) as f32;
                    let b = (vc[c] as f64 - 0.5 * vin) as f32;
                    let dpa = diode_sim(a, vb, vl);
                    let dma = diode_sim(-a, vb, vl);
                    let dpb = diode_sim(b, vb, vl);
                    let dmb = diode_sim(-b, vb, vl);
                    let res = dpa + dma - dpb - dmb;
                    res_l += res * self.pan_l[u];
                    res_r += res * self.pan_r[u];
                }
            }
            let mut outl = gscale * res_l;
            let mut outr = gscale * res_r;
            outl = (1.5 * outl as f64 - 0.5 * (outl * outl * outl) as f64) as f32;
            outr = (1.5 * outr as f64 - 0.5 * (outr * outr * outr) as f64) as f32;
            os[0][i] = outl;
            os[1][i] = outr;
        }

        {
            let (a, b) = os.split_at_mut(1);
            self.halfband_out
                .process_block_d2(&mut a[0], &mut b[0], BLOCK_SIZE_OS);
        }
        let mut wet_l = [0.0f32; BLOCK_SIZE];
        let mut wet_r = [0.0f32; BLOCK_SIZE];
        wet_l.copy_from_slice(&os[0][..BLOCK_SIZE]);
        wet_r.copy_from_slice(&os[1][..BLOCK_SIZE]);

        // Apply the filters
        let om = self.hp.calc_omega(s, fx.f(RM_LOWCUT) as f64 / 12.0);
        self.hp.coeff_hp(om, 0.707);
        let om = self.lp.calc_omega(s, fx.f(RM_HIGHCUT) as f64 / 12.0);
        self.lp.coeff_lp2b(om, 0.707);
        if !fx.p(RM_HIGHCUT).deactivated {
            self.lp.process_block(&mut wet_l, &mut wet_r);
        }
        if !fx.p(RM_LOWCUT).deactivated {
            self.hp.process_block(&mut wet_l, &mut wet_r);
        }
        self.mix
            .fade_2_blocks_inplace(data_l, &wet_l, data_r, &wet_r);
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn get_ringout_decay(&self) -> i32 {
        self.ringout_value
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout_value
    }
}

impl EffectStatics for RingModulatorEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[RM_CARRIER_SHAPE].set_type_with_label(Ct::ringmod_sineoscmode, "Shape");
        p[RM_CARRIER_FREQ].set_type_with_label(Ct::freq_ringmod, "Frequency");
        p[RM_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[RM_UNISON_VOICES].set_type_with_label(Ct::osccount, "Unison Voices");
        p[RM_DIODE_FWDBIAS].set_type_with_label(Ct::percent, "Forward Bias");
        p[RM_DIODE_LINREGION].set_type_with_label(Ct::percent, "Linear Region");
        p[RM_LOWCUT].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[RM_HIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[RM_MIX].set_type_with_label(Ct::percent, "Mix");
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[RM_CARRIER_FREQ].val.f = 60.0;
        p[RM_CARRIER_SHAPE].val.i = 0;
        p[RM_DIODE_FWDBIAS].val.f = 0.3;
        p[RM_DIODE_LINREGION].val.f = 0.7;
        p[RM_UNISON_DETUNE].val.f = 0.2;
        p[RM_UNISON_VOICES].val.i = 1;
        p[RM_LOWCUT].val.f = p[RM_LOWCUT].val_min.f;
        p[RM_LOWCUT].deactivated = false;
        p[RM_HIGHCUT].val.f = p[RM_HIGHCUT].val_max.f;
        p[RM_HIGHCUT].deactivated = false;
        p[RM_MIX].val.f = 1.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev <= 15 {
            p[RM_LOWCUT].deactivated = false;
            p[RM_HIGHCUT].deactivated = false;
        }
    }
}
