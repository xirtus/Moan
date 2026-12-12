// SPDX-License-Identifier: GPL-3.0-or-later
//! Audio Input oscillator: port of Surge XT `dsp/oscillators/AudioInputOscillator.cpp/.h`.
//! Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio.
//! GPL-3.0-or-later.
//!
//! Plays the host's (oversampled) audio input, with channel balance and gain; in scene B it can
//! also mix in scene A's output (`Storage::audio_otherscene`). Optional low/high cut biquads.
use crate::local_bb::BiquadFilter;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const AUDIOIN_CHANNEL: usize = 0;
pub const AUDIOIN_GAIN: usize = 1;
pub const AUDIOIN_SCENE_A_CHAN: usize = 2;
pub const AUDIOIN_SCENE_A_GAIN: usize = 3;
pub const AUDIOIN_SCENE_A_MIX: usize = 4;
pub const AUDIOIN_LOWCUT: usize = 5;
pub const AUDIOIN_HIGHCUT: usize = 6;

/// Sample `k` (0..BLOCK_SIZE_OS) of the oversampled audio input, channel `ch`.
///
/// Surge reads `storage->audio_in[ch][k]`, a `BLOCK_SIZE_OS` buffer the synth fills each block
/// by 2x upsampling the host input with its `halfbandIN` filter. Core's `Storage::audio_in` is
/// documented as the non-oversampled input; if it is `BLOCK_SIZE` long we hold each input
/// sample for two oversampled samples until the engine provides the upsampled buffer. When
/// core's buffer is `BLOCK_SIZE_OS` long it is read directly, exactly as upstream.
#[inline]
pub fn audio_in_os(storage: &Storage, ch: usize, k: usize) -> f32 {
    let a = &storage.audio_in[ch];
    if a.len() == BLOCK_SIZE_OS {
        a[k]
    } else {
        a[k * a.len() / BLOCK_SIZE_OS]
    }
}

pub struct AudioInputOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    lp: BiquadFilter,
    hp: BiquadFilter,
}

/// Surge decides `isInSceneB` from the oscillator storage's address; here the scene index is
/// on the parameters (0 = scene A, 1 = scene B).
#[inline]
fn is_in_scene_b(params: &[Parameter]) -> bool {
    params[sid::OSC_TYPE].scene == 1
}

impl AudioInputOscillator {
    pub fn new(_storage: &Storage) -> Self {
        AudioInputOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
        }
    }

    fn apply_filter(&mut self, ctx: &OscCtx) {
        let o = &ctx.osc;
        let storage = ctx.storage;
        let lc = o.p(AUDIOIN_LOWCUT);
        let hc = o.p(AUDIOIN_HIGHCUT);
        if !lc.deactivated {
            let pv = limit_range(o.f(AUDIOIN_LOWCUT), lc.val_min.f, lc.val_max.f);
            self.hp.coeff_hp(
                BiquadFilter::calc_omega(storage, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        if !hc.deactivated {
            let pv = limit_range(o.f(AUDIOIN_HIGHCUT), hc.val_min.f, hc.val_max.f);
            self.lp.coeff_lp2b(
                BiquadFilter::calc_omega(storage, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        let mut k = 0;
        while k < BLOCK_SIZE_OS {
            if !lc.deactivated {
                self.hp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
            if !hc.deactivated {
                self.lp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
            k += BLOCK_SIZE;
        }
    }
}

impl Oscillator for AudioInputOscillator {
    fn init(&mut self, ctx: &OscCtx, _pitch: f32, _is_display: bool, _nonzero_init_drift: bool) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        self.hp.coeff_instantize();
        self.lp.coeff_instantize();

        self.hp.coeff_hp(
            BiquadFilter::calc_omega(storage, o.static_f(AUDIOIN_LOWCUT) as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );
        self.lp.coeff_lp2b(
            BiquadFilter::calc_omega(storage, o.static_f(AUDIOIN_HIGHCUT) as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );
    }

    fn process_block(
        &mut self,
        ctx: &OscCtx,
        _pitch: f32,
        _drift: f32,
        stereo: bool,
        _fm: Option<&[f32; BLOCK_SIZE_OS]>,
        _fm_depth: f32,
    ) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        let scene_b = is_in_scene_b(o.params);

        let use_other_scene = scene_b && o.f(AUDIOIN_SCENE_A_MIX) > 0.0;

        let in_gain = storage.db_to_linear(o.f(AUDIOIN_GAIN));
        let in_ch_mix = limit_range(o.f(AUDIOIN_CHANNEL), -1.0, 1.0);
        let scene_gain = storage.db_to_linear(o.f(AUDIOIN_SCENE_A_GAIN));
        let scene_ch_mix = limit_range(o.f(AUDIOIN_SCENE_A_CHAN), -1.0, 1.0);
        let scene_mix = o.f(AUDIOIN_SCENE_A_MIX);
        let inverse_mix = 1.0f32 - scene_mix;

        let l = in_gain * (1.0 - in_ch_mix);
        let r = in_gain * (1.0 + in_ch_mix);

        let sl = scene_gain * (1.0 - scene_ch_mix);
        let sr = scene_gain * (1.0 + scene_ch_mix);

        let other = &storage.audio_otherscene;

        if stereo {
            for k in 0..BLOCK_SIZE_OS {
                let (i0, i1) = (audio_in_os(storage, 0, k), audio_in_os(storage, 1, k));
                if use_other_scene {
                    self.output[k] = (l * i0 * inverse_mix) + (sl * other[0][k] * scene_mix);
                    self.output_r[k] = (r * i1 * inverse_mix) + (sr * other[1][k] * scene_mix);
                } else {
                    self.output[k] = l * i0;
                    self.output_r[k] = r * i1;
                }
            }
        } else {
            for k in 0..BLOCK_SIZE_OS {
                let (i0, i1) = (audio_in_os(storage, 0, k), audio_in_os(storage, 1, k));
                if use_other_scene {
                    self.output[k] = (((l * i0) + (r * i1)) * inverse_mix)
                        + (((sl * other[0][k]) + (sr * other[1][k])) * scene_mix);
                } else {
                    self.output[k] = l * i0 + r * i1;
                }
            }
        }

        self.apply_filter(ctx);
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for AudioInputOscillator {
    fn init_ctrltypes(params: &mut [Parameter], scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[AUDIOIN_CHANNEL].set_type_with_label(Ct::percent_bipolar_stereo, "Audio In Channel");
        p[AUDIOIN_GAIN].set_type_with_label(Ct::decibel, "Audio In Gain");
        if scene == 1 {
            p[AUDIOIN_SCENE_A_CHAN]
                .set_type_with_label(Ct::percent_bipolar_stereo, "Scene A Channel");
            p[AUDIOIN_SCENE_A_GAIN].set_type_with_label(Ct::decibel, "Scene A Gain");
            p[AUDIOIN_SCENE_A_MIX].set_type_with_label(Ct::percent, "Scene A Mix");
        }
        p[AUDIOIN_LOWCUT].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[AUDIOIN_HIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
    }
    fn init_default_values(params: &mut [Parameter]) {
        let scene_b = is_in_scene_b(params);
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[AUDIOIN_CHANNEL].val.f = 0.0;
        p[AUDIOIN_GAIN].val.f = 0.0;
        if scene_b {
            p[AUDIOIN_SCENE_A_CHAN].val.f = 0.0;
            p[AUDIOIN_SCENE_A_GAIN].val.f = 0.0;
            p[AUDIOIN_SCENE_A_MIX].val.f = 0.0;
        }
        // low cut at the bottom
        p[AUDIOIN_LOWCUT].val.f = p[AUDIOIN_LOWCUT].val_min.f;
        p[AUDIOIN_LOWCUT].deactivated = true;
        // high cut at the top
        p[AUDIOIN_HIGHCUT].val.f = p[AUDIOIN_HIGHCUT].val_max.f;
        p[AUDIOIN_HIGHCUT].deactivated = true;
    }
    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current: i32,
    ) {
        if streaming_revision <= 12 {
            let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
            p[AUDIOIN_LOWCUT].val.f = p[AUDIOIN_LOWCUT].val_min.f; // low cut at the bottom
            p[AUDIOIN_LOWCUT].deactivated = true;
            p[AUDIOIN_HIGHCUT].val.f = p[AUDIOIN_HIGHCUT].val_max.f; // high cut at the top
            p[AUDIOIN_HIGHCUT].deactivated = true;
        }
    }
}
