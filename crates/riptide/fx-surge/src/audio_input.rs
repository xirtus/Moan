// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/AudioInputEffect.{h,cpp}`.
//! Copyright the Surge Synth Team.
//!
//! Parameter groups: Audio Input (0-2), Effect Input (3-5), Scene Input (6-8; only in scene
//! insert slots, labelled "Scene B Input" in scene A inserts and vice versa), Output (9-10).
//!
//! The scene-input path needs the *other* scene's output, which the engine must hand in
//! with [`AudioInputEffect::set_scene_input`] before each `process` (upstream reads it from
//! `storage->scenesOutputData`); the slot kind is set with [`AudioInputEffect::set_slot_type`].

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;

use crate::local_bb::lipol::{LipolPs, LipolPsBlock};
use crate::local_bb::misc::{decode_ms, encode_ms};

pub const IN_AUDIO_INPUT_CHANNEL: usize = 0;
pub const IN_AUDIO_INPUT_PAN: usize = 1;
pub const IN_AUDIO_INPUT_LEVEL: usize = 2;
pub const IN_EFFECT_INPUT_CHANNEL: usize = 3;
pub const IN_EFFECT_INPUT_PAN: usize = 4;
pub const IN_EFFECT_INPUT_LEVEL: usize = 5;
pub const IN_SCENE_INPUT_CHANNEL: usize = 6;
pub const IN_SCENE_INPUT_PAN: usize = 7;
pub const IN_SCENE_INPUT_LEVEL: usize = 8;
pub const IN_OUTPUT_WIDTH: usize = 9;
pub const IN_OUTPUT_MIX: usize = 10;

/// Upstream `effect_slot_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotType {
    AInsert,
    BInsert,
    Send,
    Global,
}

type Lip = LipolPs<BLOCK_SIZE, true>;

#[derive(Default, Clone, Copy)]
struct SliderSmoothing {
    left_g: Lip,
    right_g: Lip,
    left_p: Lip,
    right_p: Lip,
    omleft_p: Lip,
    omright_p: Lip,
    level: Lip,
}

impl SliderSmoothing {
    fn reset_first_run(&mut self) {
        for l in [
            &mut self.left_g,
            &mut self.left_p,
            &mut self.omleft_p,
            &mut self.right_g,
            &mut self.right_p,
            &mut self.omright_p,
            &mut self.level,
        ] {
            l.first_run = true;
        }
    }

    fn apply(
        &mut self,
        s: &Storage,
        l: &mut [f32; BLOCK_SIZE],
        r: &mut [f32; BLOCK_SIZE],
        channel: f32,
        pan: f32,
        level_db: f32,
    ) {
        let (left_gain, right_gain) = if channel < 0.0 {
            (1.0, 1.0 + channel)
        } else {
            (1.0 - channel, 1.0)
        };
        self.left_g.set_target(left_gain);
        self.right_g.set_target(right_gain);
        self.left_g.multiply_block(l);
        self.right_g.multiply_block(r);

        let mut t0 = *l;
        let mut t1 = *r;
        let left_to_left = if pan < 0.0 { 1.0 } else { 1.0 - pan };
        let right_to_right = if pan > 0.0 { 1.0 } else { 1.0 + pan };
        self.left_p.set_target(left_to_left);
        self.right_p.set_target(right_to_right);
        self.omleft_p.set_target(1.0 - left_to_left);
        self.omright_p.set_target(1.0 - right_to_right);

        // L = L * leftToLeft + R * (1 - rightToRight)
        self.omright_p.multiply_block(&mut t1);
        self.left_p.multiply_block(l);
        for i in 0..BLOCK_SIZE {
            l[i] += t1[i];
        }
        // R = R * rightToRight + L * (1 - leftToLeft)
        self.omleft_p.multiply_block(&mut t0);
        self.right_p.multiply_block(r);
        for i in 0..BLOCK_SIZE {
            r[i] += t0[i];
        }

        self.level.set_target(s.db_to_linear(level_db));
        self.level.multiply_2_blocks(l, r);
    }
}

pub struct AudioInputEffect {
    mix: LipolPsBlock,
    width: LipolPsBlock,
    slider_smooths: [SliderSmoothing; 3],
    slot: SlotType,
    scene_in: [[f32; BLOCK_SIZE]; 2],
    ringout: i32,
    pending_init: bool,
}

impl AudioInputEffect {
    pub fn new(_storage: &Storage) -> Self {
        Self {
            mix: LipolPsBlock::new(),
            width: LipolPsBlock::new(),
            slider_smooths: Default::default(),
            slot: SlotType::Global,
            scene_in: [[0.0; BLOCK_SIZE]; 2],
            ringout: 0,
            pending_init: false,
        }
    }

    pub fn set_slot_type(&mut self, t: SlotType) {
        self.slot = t;
    }

    /// The other scene's output for this block (used only in scene insert slots).
    pub fn set_scene_input(&mut self, l: &[f32; BLOCK_SIZE], r: &[f32; BLOCK_SIZE]) {
        self.scene_in[0] = *l;
        self.scene_in[1] = *r;
    }

    /// `init_ctrltypes` for a known slot kind (the scene-input params are only typed in
    /// scene insert slots).
    pub fn init_ctrltypes_for_slot(p: &mut [Parameter; N_FX_PARAMS], slot: SlotType) {
        reset_ctrltypes(p);
        p[IN_AUDIO_INPUT_CHANNEL].set_type_with_label(Ct::percent_bipolar_stereo, "Channel");
        p[IN_AUDIO_INPUT_PAN].set_type_with_label(Ct::percent_bipolar_stereo, "Pan");
        p[IN_AUDIO_INPUT_LEVEL].set_type_with_label(Ct::decibel_attenuation_large, "Level");
        p[IN_EFFECT_INPUT_CHANNEL].set_type_with_label(Ct::percent_bipolar_stereo, "Channel");
        p[IN_EFFECT_INPUT_PAN].set_type_with_label(Ct::percent_bipolar_stereo, "Pan");
        p[IN_EFFECT_INPUT_LEVEL].set_type_with_label(Ct::decibel_attenuation_large, "Level");
        if matches!(slot, SlotType::AInsert | SlotType::BInsert) {
            p[IN_SCENE_INPUT_CHANNEL].set_type_with_label(Ct::percent_bipolar_stereo, "Channel");
            p[IN_SCENE_INPUT_PAN].set_type_with_label(Ct::percent_bipolar_stereo, "Pan");
            p[IN_SCENE_INPUT_LEVEL].set_type_with_label(Ct::decibel_attenuation_large, "Level");
        }
        p[IN_OUTPUT_WIDTH].set_type_with_label(Ct::percent_bipolar, "Width");
        p[IN_OUTPUT_MIX].set_type_with_label(Ct::percent, "Mix");
    }

    /// Group labels for a slot kind (upstream `group_label`).
    pub fn group_labels(slot: SlotType) -> &'static [&'static str] {
        match slot {
            SlotType::AInsert => &["Audio Input", "Effect Input", "Scene B Input", "Output"],
            SlotType::BInsert => &["Audio Input", "Effect Input", "Scene A Input", "Output"],
            _ => &["Audio Input", "Effect Input", "Output"],
        }
    }
}

impl Effect for AudioInputEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.width
            .set_target_instant(ctx.fx.p(IN_OUTPUT_WIDTH).val.f);
        self.mix.set_target_instant(ctx.fx.p(IN_OUTPUT_MIX).val.f);
        for ss in self.slider_smooths.iter_mut() {
            ss.reset_first_run();
        }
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

        let mut eff_l = *data_l;
        let mut eff_r = *data_r;
        self.slider_smooths[0].apply(
            s,
            &mut eff_l,
            &mut eff_r,
            fx.f(IN_EFFECT_INPUT_CHANNEL),
            fx.f(IN_EFFECT_INPUT_PAN),
            fx.f(IN_EFFECT_INPUT_LEVEL),
        );

        let mut in_l = s.audio_in[0];
        let mut in_r = s.audio_in[1];
        self.slider_smooths[1].apply(
            s,
            &mut in_l,
            &mut in_r,
            fx.f(IN_AUDIO_INPUT_CHANNEL),
            fx.f(IN_AUDIO_INPUT_PAN),
            fx.f(IN_AUDIO_INPUT_LEVEL),
        );

        if matches!(self.slot, SlotType::AInsert | SlotType::BInsert) {
            let mut sc_l = self.scene_in[0];
            let mut sc_r = self.scene_in[1];
            self.slider_smooths[2].apply(
                s,
                &mut sc_l,
                &mut sc_r,
                fx.f(IN_SCENE_INPUT_CHANNEL),
                fx.f(IN_SCENE_INPUT_PAN),
                fx.f(IN_SCENE_INPUT_LEVEL),
            );
            for i in 0..BLOCK_SIZE {
                eff_l[i] += sc_l[i];
                eff_r[i] += sc_r[i];
            }
        }

        for i in 0..BLOCK_SIZE {
            eff_l[i] += in_l[i];
            eff_r[i] += in_r[i];
        }

        // Adjust width of wet signal (Effect::applyStereoWidth)
        self.width.set_target_smoothed(fx.f(IN_OUTPUT_WIDTH));
        let mut m = [0.0f32; BLOCK_SIZE];
        let mut sd = [0.0f32; BLOCK_SIZE];
        encode_ms(&eff_l, &eff_r, &mut m, &mut sd);
        self.width.multiply_block(&mut sd);
        decode_ms(&m, &sd, &mut eff_l, &mut eff_r);

        self.mix.set_target_smoothed(fx.f(IN_OUTPUT_MIX));
        self.mix
            .fade_2_blocks_inplace(data_l, &eff_l, data_r, &eff_r);
    }

    fn suspend(&mut self) {
        // upstream uses the base Effect::suspend (no-op)
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for AudioInputEffect {
    /// Slot-agnostic form: lays out a send / global slot (no scene input). Use
    /// [`AudioInputEffect::init_ctrltypes_for_slot`] for scene inserts.
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        Self::init_ctrltypes_for_slot(p, SlotType::Global);
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[IN_AUDIO_INPUT_CHANNEL].val.f = 0.0;
        p[IN_AUDIO_INPUT_PAN].val.f = 0.0;
        p[IN_AUDIO_INPUT_LEVEL].val.f = -96.0;
        p[IN_EFFECT_INPUT_CHANNEL].val.f = 0.0;
        p[IN_EFFECT_INPUT_PAN].val.f = 0.0;
        p[IN_EFFECT_INPUT_LEVEL].val.f = 0.0;
        p[IN_SCENE_INPUT_CHANNEL].val.f = 0.0;
        p[IN_SCENE_INPUT_PAN].val.f = 0.0;
        p[IN_SCENE_INPUT_LEVEL].val.f = -96.0;
        p[IN_OUTPUT_WIDTH].val.f = 1.0;
        p[IN_OUTPUT_MIX].val.f = 1.0;
    }
}
