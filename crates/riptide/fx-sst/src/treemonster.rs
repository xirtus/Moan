// SPDX-License-Identifier: GPL-3.0-or-later
//! Treemonster. Port of sst-effects `TreeMonster.h` and `effects-shared/TreemonsterCore.h`
//! (Copyright 2018-2026 the Surge Synth Team, GPL-3.0-or-later) as wired by Surge's
//! `TreemonsterEffect.cpp/.h`.
//!
//! Parameter groups:
//! - Pitch Detection (1): `threshold`, `speed`, `hp`, `lp` (`hp` / `lp` deactivatable)
//! - Oscillator (11): `pitch`, `ring_mix`
//! - Output (17): `width`, `mix`
//!
//! Slots 8..11 are unused.
//!
//! Upstream quirks kept: the sst metadata names slot `hp` "High Cut" and slot `lp` "Low Cut"
//! (the reverse of what the filters do); `configureControlsFromFXMetadata` runs last, so those
//! are the final labels. Width is percent-bipolar but goes through the decibel width path (the
//! Surge config does not set `widthIsLinear`), so it only spans +-1 dB of side gain. The right
//! channel's ring-mod sine is scaled by the left envelope.
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lipol::LipolSse;
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use crate::local_bb::quadrature::SurgeQuadrOsc;
use core::f64::consts::PI;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 3] =
    [("Pitch Detection", 1), ("Oscillator", 11), ("Output", 17)];

pub const TM_THRESHOLD: usize = 0;
pub const TM_SPEED: usize = 1;
pub const TM_HP: usize = 2;
pub const TM_LP: usize = 3;
pub const TM_PITCH: usize = 4;
pub const TM_RING_MIX: usize = 5;
pub const TM_WIDTH: usize = 6;
pub const TM_MIX: usize = 7;
const NUM_PARAMS: usize = 8;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::float("Threshold", -96.0, 0.0, -24.0),
    Pmd::float("Speed", 0.0, 1.0, 0.5),
    Pmd::float("High Cut", -60.0, 70.0, 0.0),
    Pmd::float("Low Cut", -60.0, 70.0, 0.0),
    Pmd::float("Pitch", -60.0, 60.0, 0.0),
    Pmd::float("Ring Modulation", 0.0, 1.0, 0.5),
    Pmd::float("Width", -1.0, 1.0, 0.0),
    Pmd::float("Mix", 0.0, 1.0, 1.0),
];

const SMALLEST_WAVELENGTH: f32 = 16.0;

pub struct TreemonsterEffect {
    rm: LipolSse<BLOCK_SIZE, false>,
    width_s: LipolSse<BLOCK_SIZE, false>,
    mix: LipolSse<BLOCK_SIZE, false>,
    osc_l: SurgeQuadrOsc,
    osc_r: SurgeQuadrOsc,
    bi: i32,
    length: [f32; 2],
    lastval: [f32; 2],
    length_target: [f32; 2],
    length_smooth: [f32; 2],
    first_thresh: [bool; 2],
    lp: BiquadFilter,
    hp: BiquadFilter,
    env_a: f64,
    env_r: f64,
    env_v: [f32; 2],
    ringout: i32,
    needs_init: bool,
}

impl TreemonsterEffect {
    pub fn new(_s: &Storage) -> Self {
        TreemonsterEffect {
            rm: LipolSse::new(),
            width_s: LipolSse::new(),
            mix: LipolSse::new(),
            osc_l: SurgeQuadrOsc::new(),
            osc_r: SurgeQuadrOsc::new(),
            bi: 0,
            length: [100.0; 2],
            // uninitialised upstream
            lastval: [0.0; 2],
            length_target: [100.0; 2],
            length_smooth: [100.0; 2],
            first_thresh: [true; 2],
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            env_a: 0.0,
            env_r: 0.0,
            env_v: [0.0; 2],
            ringout: 10000000,
            needs_init: false,
        }
    }

    /// `TreemonsterCore::initialize` = `setvars(true)`, `bi = 0`.
    fn initialize(&mut self, s: &Storage, v: &Vals) {
        self.lp.suspend();
        self.hp.suspend();
        self.hp
            .coeff_hp(BiquadFilter::calc_omega(s, v.f(TM_HP) as f64 / 12.0), 0.707);
        self.hp.coeff_instantize();
        self.lp
            .coeff_lp2b(BiquadFilter::calc_omega(s, v.f(TM_LP) as f64 / 12.0), 0.707);
        self.lp.coeff_instantize();
        self.osc_l.set_rate(0.0);
        self.osc_r.set_rate(0.0);
        self.rm.set_target(1.0);
        self.width_s.set_target(0.0);
        self.mix.set_target(1.0);
        self.rm.instantize();
        self.width_s.instantize();
        self.mix.instantize();
        let sr = s.samplerate as f64;
        self.env_a = 0.01f64.powf(1.0 / (5.0 * sr * 0.001));
        self.env_r = 0.01f64.powf(1.0 / (500.0 * sr * 0.001));
        self.env_v = [0.0; 2];
        self.length = [100.0; 2];
        self.length_target = [100.0; 2];
        self.length_smooth = [100.0; 2];
        self.first_thresh = [true; 2];
        self.osc_l.set_phase(0.0);
        self.osc_r.set_phase((PI / 2.0) as f32);
        self.bi = 0;
        self.needs_init = false;
    }

    /// `processWithoutMixOrWith`. Upstream also fills `smoothedPitch` / `envelopeOut` member
    /// arrays that nothing in the effect reads; they are not kept here.
    fn process_wet(
        &mut self,
        s: &Storage,
        v: &Vals,
        data_l: &Block,
        data_r: &Block,
        l: &mut Block,
        r: &mut Block,
    ) {
        let mut tbuf = [*data_l, *data_r];
        let mut env_sine = [[0.0f32; BLOCK_SIZE]; 2];
        let thres = s.db_to_linear(v.f(TM_THRESHOLD).clamp(-96.0, 0.0));
        *l = *data_l;
        *r = *data_r;
        {
            let [t0, t1] = &mut tbuf;
            if !v.deact(TM_HP) {
                self.hp
                    .coeff_hp(BiquadFilter::calc_omega(s, v.f(TM_HP) as f64 / 12.0), 0.707);
                self.hp.process_block(t0, t1);
            }
            if !v.deact(TM_LP) {
                self.lp
                    .coeff_lp2b(BiquadFilter::calc_omega(s, v.f(TM_LP) as f64 / 12.0), 0.707);
                self.lp.process_block(t0, t1);
            }
        }
        let sr = s.samplerate as f64;
        let mut qs = v.f(TM_SPEED).clamp(0.0, 1.0);
        qs *= qs * qs * qs;
        let speed = (0.9999 - qs as f64 * 0.0999 / 128.0) as f32;
        let number_of_steps = (BLOCK_SIZE as f64 * 48000.0 / sr) as f32;
        let mut i = 0;
        while (i as f32) < number_of_steps {
            for c in 0..2 {
                self.length_smooth[c] =
                    speed * self.length_smooth[c] + (1.0 - speed) * self.length_target[c];
            }
            i += 1;
        }
        let two_to_pitch = 2.0f32.powf(v.f(TM_PITCH) * (1.0 / 12.0));
        self.osc_l.set_rate(
            ((2.0 * PI / 2.0f32.max(self.length_smooth[0]) as f64) * two_to_pitch as f64) as f32,
        );
        self.osc_r.set_rate(
            ((2.0 * PI / 2.0f32.max(self.length_smooth[1]) as f64) * two_to_pitch as f64) as f32,
        );
        for k in 0..BLOCK_SIZE {
            for c in 0..2 {
                let x = if c == 0 { data_l[k] } else { data_r[k] };
                let e = self.env_v[c];
                let a = if x > e { self.env_a } else { self.env_r };
                self.env_v[c] = (a * (e - x) as f64 + x as f64) as f32;
            }
            for c in 0..2 {
                if self.lastval[c] < 0.0 && tbuf[c][k] >= 0.0 {
                    if tbuf[c][k] > thres && self.length[c] > SMALLEST_WAVELENGTH {
                        self.length_target[c] = if self.length[c] > self.length_smooth[c] * 10.0 {
                            self.length_smooth[c]
                        } else {
                            self.length[c]
                        };
                        if self.first_thresh[c] {
                            self.length_smooth[c] = self.length[c];
                        }
                        self.first_thresh[c] = false;
                    }
                    self.length[c] = 0.0;
                }
            }
            self.osc_l.process();
            self.osc_r.process();
            l[k] = self.osc_l.r;
            r[k] = self.osc_r.r;
            env_sine[0][k] = self.osc_l.r * self.env_v[0];
            env_sine[1][k] = self.osc_r.r * self.env_v[0];
            self.length[0] += 1.0;
            self.length[1] += 1.0;
            self.lastval[0] = tbuf[0][k];
            self.lastval[1] = tbuf[1][k];
        }
        for k in 0..BLOCK_SIZE {
            tbuf[0][k] = l[k] * data_l[k];
            tbuf[1][k] = r[k] * data_r[k];
        }
        self.rm
            .set_target_smoothed(v.f(TM_RING_MIX).clamp(0.0, 1.0));
        self.rm.fade_blocks(&env_sine[0], &tbuf[0], l);
        self.rm.fade_blocks(&env_sine[1], &tbuf[1], r);
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        self.width_s
            .set_target_smoothed(s.db_to_linear(v.f(TM_WIDTH)));
        self.mix.set_target_smoothed(v.f(TM_MIX));
        let mut wet_l = [0.0f32; BLOCK_SIZE];
        let mut wet_r = [0.0f32; BLOCK_SIZE];
        self.process_wet(s, v, data_l, data_r, &mut wet_l, &mut wet_r);
        apply_stereo_width(&mut wet_l, &mut wet_r, &self.width_s);
        self.mix
            .fade_2_blocks_inplace(data_l, &wet_l, data_r, &wet_r);
    }
}

impl EffectStatics for TreemonsterEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type(
            &mut p[TM_THRESHOLD],
            Ct::decibel_attenuation_large,
            "Threshold",
        );
        p[TM_THRESHOLD].val_default.f = -24.0;
        set_type(&mut p[TM_SPEED], Ct::percent, "Speed");
        p[TM_SPEED].val_default.f = 0.5;
        set_type(&mut p[TM_HP], Ct::freq_audible_deactivatable_hp, "Low Cut");
        set_type(&mut p[TM_LP], Ct::freq_audible_deactivatable_lp, "High Cut");
        set_type(&mut p[TM_PITCH], Ct::pitch, "Pitch");
        set_type(&mut p[TM_RING_MIX], Ct::percent, "Ring Modulation");
        p[TM_RING_MIX].val_default.f = 0.5;
        set_type(&mut p[TM_WIDTH], Ct::percent_bipolar, "Width");
        set_type(&mut p[TM_MIX], Ct::percent, "Mix");
        p[TM_MIX].val_default.f = 1.0;
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        adapter_init_default_values(p, &PMD);
    }
}

impl Effect for TreemonsterEffect {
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
        1000
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
