// SPDX-License-Identifier: GPL-3.0-or-later
//! Phaser. Port of sst-effects `Phaser.h` (Copyright 2018-2026 the Surge Synth Team; the
//! original phaser dates from Surge 1, 2004-2018 Claes Johanson / Vember Audio),
//! GPL-3.0-or-later, as wired by Surge's `PhaserEffect.cpp/.h`.
//!
//! Parameter groups:
//! - Modulation (1): `mod_wave`, `mod_rate`, `mod_depth`, `stereo`
//! - Stages (11): `stages`, `spread`, `center`, `sharpness`, `feedback`
//! - Filter (23): `tone`
//! - Output (27): `width`, `mix`
//!
//! `mod_rate` is temposyncable and deactivatable (deactivated = manual LFO phase);
//! `tone` is deactivatable. `spread` is dynamically deactivated when `stages == 1`
//! ("Legacy (4 Stages)" mode).
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::fx_mod_control::FxModControl;
use crate::local_bb::lipol::{Lipol, LipolSse};
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use alloc::vec::Vec;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 4] = [
    ("Modulation", 1),
    ("Stages", 11),
    ("Filter", 23),
    ("Output", 27),
];

pub const PH_CENTER: usize = 0;
pub const PH_FEEDBACK: usize = 1;
pub const PH_SHARPNESS: usize = 2;
pub const PH_MOD_RATE: usize = 3;
pub const PH_MOD_DEPTH: usize = 4;
pub const PH_STEREO: usize = 5;
pub const PH_MIX: usize = 6;
pub const PH_WIDTH: usize = 7;
pub const PH_STAGES: usize = 8;
pub const PH_SPREAD: usize = 9;
pub const PH_MOD_WAVE: usize = 10;
pub const PH_TONE: usize = 11;
const NUM_PARAMS: usize = 12;

const SLOWRATE: i32 = 8;
const MAX_STAGES: usize = 16;
const DEFAULT_STAGES: i32 = 4;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::float("Center", -1.0, 1.0, 0.0),
    Pmd::float("Feedback", -1.0, 1.0, 0.0),
    Pmd::float("Sharpness", -1.0, 1.0, 0.0),
    Pmd::float("Rate", -7.0, 9.0, 0.0),
    Pmd::float("Depth", 0.0, 1.0, 0.0),
    Pmd::float("Stereo", 0.0, 1.0, 0.0),
    Pmd::float("Mix", 0.0, 1.0, 0.5),
    Pmd::float("Width", -24.0, 24.0, 0.0),
    Pmd::int("Count", 1.0, 16.0, 4.0),
    Pmd::float("Spread", 0.0, 1.0, 0.0),
    Pmd::int("Waveform", 0.0, 6.0, 0.0),
    Pmd::float("Tone", -1.0, 1.0, 0.0),
];

const LEGACY_FREQ: [f32; 4] = [1.5 / 12.0, 19.5 / 12.0, 35.0 / 12.0, 50.0 / 12.0];
const LEGACY_SPAN: [f32; 4] = [2.0, 1.5, 1.0, 0.5];

pub struct PhaserEffect {
    width_s: LipolSse<BLOCK_SIZE, false>,
    mix: LipolSse<BLOCK_SIZE, false>,
    l: [f32; BLOCK_SIZE],
    r: [f32; BLOCK_SIZE],
    feedback: Lipol<true>,
    tone: Lipol<true>,
    n_stages: i32,
    n_bq_units: i32,
    n_bq_units_initialised: i32,
    d_l: f32,
    d_r: f32,
    biquad: Vec<BiquadFilter>,
    lp: BiquadFilter,
    hp: BiquadFilter,
    bi: i32,
    mod_lfo: FxModControl<BLOCK_SIZE>,
    /// Feedback value seen by the last block (for `get_ringout_decay`, which has no ctx).
    last_fb: f32,
    ringout: i32,
    needs_init: bool,
}

impl PhaserEffect {
    pub fn new(s: &Storage) -> Self {
        // All 32 biquads are allocated up front (upstream news them lazily in init_stages,
        // which would allocate on the audio thread). Untouched ones are in their fresh state.
        let mut feedback = Lipol::new(BLOCK_SIZE);
        feedback.set_block_size(BLOCK_SIZE * SLOWRATE as usize);
        PhaserEffect {
            width_s: LipolSse::new(),
            mix: LipolSse::new(),
            l: [0.0; BLOCK_SIZE],
            r: [0.0; BLOCK_SIZE],
            feedback,
            tone: Lipol::new(BLOCK_SIZE),
            n_stages: DEFAULT_STAGES,
            n_bq_units: DEFAULT_STAGES << 1,
            n_bq_units_initialised: DEFAULT_STAGES << 1,
            d_l: 0.0,
            d_r: 0.0,
            biquad: (0..MAX_STAGES * 2).map(|_| BiquadFilter::new()).collect(),
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            bi: 0,
            mod_lfo: FxModControl::new(0.0, 0.0, s.rand_u32()),
            last_fb: 0.0,
            ringout: 10000000,
            needs_init: false,
        }
    }

    fn initialize(&mut self, s: &Storage) {
        self.bi = 0;
        self.d_l = 0.0;
        self.d_r = 0.0;
        for i in 0..self.n_bq_units_initialised as usize {
            self.biquad[i].suspend();
        }
        self.l = [0.0; BLOCK_SIZE];
        self.r = [0.0; BLOCK_SIZE];
        self.lp.suspend();
        self.hp.suspend();
        self.lp.coeff_instantize();
        self.hp.coeff_instantize();
        self.mix.set_target(1.0);
        self.tone.instantize();
        self.width_s.instantize();
        self.mix.instantize();
        self.mod_lfo.set_sample_rate(s.samplerate as f64);
        self.needs_init = false;
    }

    fn init_stages(&mut self, v: &Vals) {
        // Clamped to the allocated range (upstream would index out of bounds above 16).
        self.n_stages = v.i(PH_STAGES).clamp(0, MAX_STAGES as i32);
        self.n_bq_units = self.n_stages * 2;
        if self.n_bq_units_initialised < self.n_bq_units {
            self.n_bq_units_initialised = self.n_bq_units;
        }
    }

    fn setvars(&mut self, s: &Storage, v: &Vals) {
        self.init_stages(v);
        let mut rate =
            s.envelope_rate_linear(-v.f(PH_MOD_RATE)) as f64 * v.tsr(s, PH_MOD_RATE) as f64;
        rate *= SLOWRATE as f32 as f64;
        let mwave = v.i(PH_MOD_WAVE);
        let depth = v.f(PH_MOD_DEPTH).clamp(0.0, 2.0);
        let stereo = v.f(PH_STEREO).clamp(0.0, 1.0);
        if v.deact(PH_MOD_RATE) {
            let rmin = -7.0f32;
            let rmax = 9.0f32;
            let phase = ((v.f(PH_MOD_RATE) - rmin) / (rmax - rmin)).clamp(0.0, 1.0);
            self.mod_lfo
                .process_start_of_block(mwave, 0.0, depth, phase, stereo);
        } else {
            self.mod_lfo
                .process_start_of_block(mwave, rate as f32, depth, 0.0, stereo);
        }
        let lfo = self.mod_lfo.value_stereo();
        let center = v.f(PH_CENTER);
        let sharp = 1.0 + 0.8 * v.f(PH_SHARPNESS) as f64;
        if self.n_stages < 2 {
            for i in 0..2 {
                let base = 2.0 * center + LEGACY_FREQ[i];
                let om = BiquadFilter::calc_omega(s, (base + LEGACY_SPAN[i] * lfo[0]) as f64);
                self.biquad[2 * i].coeff_apf(om, sharp);
                let om = BiquadFilter::calc_omega(s, (base + LEGACY_SPAN[i] * lfo[1]) as f64);
                self.biquad[2 * i + 1].coeff_apf(om, sharp);
            }
        } else {
            let spread = v.f(PH_SPREAD) as f64;
            for i in 0..self.n_stages as usize {
                let cpow =
                    2.0f32.powf(((i as f64 + 1.0) * 2.0 / self.n_stages as f64) as f32) as f64;
                let base = 2.0 * center as f64 + spread * cpow;
                let om = BiquadFilter::calc_omega(s, base + 2.0 / (i as f64 + 1.0) * lfo[0] as f64);
                self.biquad[2 * i].coeff_apf(om, sharp);
                let om = BiquadFilter::calc_omega(s, base + 2.0 / (i as f64 + 1.0) * lfo[1] as f64);
                self.biquad[2 * i + 1].coeff_apf(om, sharp);
            }
        }
        self.feedback.new_value(0.95 * v.f(PH_FEEDBACK));
        self.tone.new_value(v.f(PH_TONE).clamp(-1.0, 1.0));
        self.width_s
            .set_target_smoothed(s.db_to_linear(v.f(PH_WIDTH)));
        let (clo, cmid, chi) = (-12.0f32, 67.0f32, -33.0f32);
        let mut hp_cutoff = chi;
        let mut lp_cutoff = cmid;
        if self.tone.v > 0.0 {
            hp_cutoff = self.tone.v * (cmid - chi) + chi;
        } else {
            lp_cutoff = -self.tone.v * (clo - cmid) + cmid;
        }
        self.lp.coeff_lp(
            BiquadFilter::calc_omega(s, ((lp_cutoff as f64 / 12.0) - 2.0f32 as f64) as f32 as f64),
            0.707,
        );
        self.hp.coeff_hp(
            BiquadFilter::calc_omega(s, ((hp_cutoff as f64 / 12.0) - 2.0f32 as f64) as f32 as f64),
            0.707,
        );
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        if self.bi == 0 {
            self.setvars(s, v);
        }
        self.bi = (self.bi + 1) & (SLOWRATE - 1);
        for i in 0..BLOCK_SIZE {
            self.feedback.process();
            self.tone.process();
            self.d_l = data_l[i] + self.d_l * self.feedback.v;
            self.d_r = data_r[i] + self.d_r * self.feedback.v;
            self.d_l = self.d_l.clamp(-32.0, 32.0);
            self.d_r = self.d_r.clamp(-32.0, 32.0);
            for st in 0..self.n_stages as usize {
                self.d_l = self.biquad[2 * st].process_sample(self.d_l);
                self.d_r = self.biquad[2 * st + 1].process_sample(self.d_r);
            }
            self.l[i] = self.d_l;
            self.r[i] = self.d_r;
        }
        if !v.deact(PH_TONE) {
            self.lp.process_block(&mut self.l, &mut self.r);
            self.hp.process_block(&mut self.l, &mut self.r);
        }
        apply_stereo_width(&mut self.l, &mut self.r, &self.width_s);
        self.mix.set_target_smoothed(v.f(PH_MIX).clamp(0.0, 1.0));
        self.mix
            .fade_2_blocks_inplace(data_l, &self.l, data_r, &self.r);
    }

    /// `PhaserEffect::remapLegacyWaveform` + sst `remapParametersForStreamingVersion(1)`.
    fn remap_legacy_waveform(p: &mut [Parameter; N_FX_PARAMS]) {
        let w = p[PH_MOD_WAVE].val.i;
        if w == 3 || w == 4 {
            p[PH_MOD_WAVE].val.i = w + 2;
            p[PH_STEREO].val.f = 1.0;
        } else if w == 5 {
            p[PH_MOD_WAVE].val.i = w - 1;
        }
    }

    /// Ringout as upstream's `getRingoutDecay`, which reads the current feedback value.
    fn ringout_for(fb: f32) -> i32 {
        if !(-1.0..=1.0).contains(&fb) {
            -1
        } else if fb > 0.9 || fb < -0.9 {
            5000
        } else if fb > 0.5 || fb < -0.5 {
            3000
        } else {
            1000
        }
    }
}

impl EffectStatics for PhaserEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type(&mut p[PH_MOD_WAVE], Ct::fxlfowave_extended, "Waveform");
        set_type(&mut p[PH_MOD_RATE], Ct::lforate_deactivatable, "Rate");
        set_type(&mut p[PH_MOD_DEPTH], Ct::percent, "Depth");
        set_type(&mut p[PH_STEREO], Ct::percent, "Stereo");
        set_type(&mut p[PH_STAGES], Ct::phaser_stages, "Count");
        set_type(&mut p[PH_SPREAD], Ct::percent, "Spread");
        set_type(&mut p[PH_CENTER], Ct::percent_bipolar, "Center");
        set_type(&mut p[PH_SHARPNESS], Ct::percent_bipolar, "Sharpness");
        set_type(&mut p[PH_FEEDBACK], Ct::percent_bipolar, "Feedback");
        set_type(&mut p[PH_TONE], Ct::percent_bipolar_deactivatable, "Tone");
        set_type(&mut p[PH_WIDTH], Ct::decibel_narrow, "Width");
        set_type(&mut p[PH_MIX], Ct::percent, "Mix");
        // Surge sets a dynamic deactivation on `spread` (true when stages == 1); the host
        // should evaluate `spread_dynamically_deactivated`.
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        adapter_init_default_values(p, &PMD);
    }
    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], rev: i32, _c: i32) {
        if rev <= 13 {
            p[PH_STAGES].val.i = 4;
            p[PH_WIDTH].val.f = 0.0;
        }
        if rev <= 15 {
            p[PH_MOD_WAVE].val.i = 1;
            p[PH_MOD_RATE].deactivated = false;
        }
        if rev <= 17 {
            p[PH_TONE].val.f = 0.0;
            p[PH_TONE].deactivated = true;
        }
        if rev < 30 {
            Self::remap_legacy_waveform(p);
        }
    }
}

/// Surge's `PhaserDeactivate`: `spread` is greyed out in legacy (1-stage) mode.
pub fn spread_dynamically_deactivated(p: &[Parameter; N_FX_PARAMS]) -> bool {
    p[PH_STAGES].val.i == 1
}

impl Effect for PhaserEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.initialize(ctx.storage);
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        if self.needs_init {
            self.initialize(ctx.storage);
        }
        let v = Vals::from_ctx(ctx);
        self.process_block(ctx.storage, &v, l, r);
        self.last_fb = v.f(PH_FEEDBACK);
    }
    fn suspend(&mut self) {
        self.needs_init = true;
    }
    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.mod_lfo.set_sample_rate(ctx.storage.samplerate as f64);
        self.initialize(ctx.storage);
    }
    fn get_ringout_decay(&self) -> i32 {
        Self::ringout_for(self.last_fb)
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
