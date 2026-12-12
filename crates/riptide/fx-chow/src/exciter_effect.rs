// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/ExciterEffect.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury).
//!
//! Exciter effect based on the Aphex Aural Exciter; see
//! <https://jatinchowdhury18.medium.com/complex-nonlinearities-epsiode-2-harmonic-exciter-cd883d888a43>.
//!
//! Parameter groups (Surge `group_label` / ypos):
//! - "Exciter" (ypos 1): Drive, Tone
//! - "Shape" (ypos 7): Attack, Release
//! - "Output" (ypos 13): Mix
use crate::exciter::level_detector::LevelDetector;
use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::clamp01;
use crate::local_bb::lipol::LipolPs;
use crate::shared::oversampling::Oversampling;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::fx::{reset_ctrltypes, Effect, FxCtx};
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::{Ct, Parameter, Storage};

pub const EXCITER_DRIVE: usize = 0;
pub const EXCITER_TONE: usize = 1;
pub const EXCITER_ATT: usize = 2;
pub const EXCITER_REL: usize = 3;
pub const EXCITER_MIX: usize = 4;
pub const EXCITER_NUM_CTRLS: usize = 5;

pub const GROUP_LABELS: [(&str, i32); 3] = [("Exciter", 1), ("Shape", 7), ("Output", 13)];

const LOW_FREQ: f64 = 500.0;
const HIGH_FREQ: f64 = 10000.0;
const Q_VAL: f64 = 0.7071;
const PI: f64 = core::f64::consts::PI;

/// `ct_comp_attack_ms` displayInfo.b (`ATwoToTheBx`, a = 1 ms): log2(100 / 1).
pub fn comp_attack_display_b() -> f32 {
    (100.0f32 / 1.0).log2()
}
/// `ct_comp_release_ms` displayInfo.b (`ATwoToTheBx`, a = 10 ms): log2(1000 / 10).
pub fn comp_release_display_b() -> f32 {
    (1000.0f32 / 10.0).log2()
}

pub struct ExciterEffect {
    os: Oversampling<1>,
    tone_filter: BiquadFilter,
    level_detector: LevelDetector,
    wet_gain: LipolPs,
    drive_gain: LipolPs,
    dry_l: [f32; BLOCK_SIZE],
    dry_r: [f32; BLOCK_SIZE],
    pending_init: bool,
    ringout: i32,
}

impl ExciterEffect {
    pub fn new(_storage: &Storage) -> Self {
        ExciterEffect {
            os: Oversampling::new(),
            tone_filter: BiquadFilter::new(),
            level_detector: LevelDetector::default(),
            wet_gain: LipolPs::new(),
            drive_gain: LipolPs::new(),
            dry_l: [0.0; BLOCK_SIZE],
            dry_r: [0.0; BLOCK_SIZE],
            pending_init: false,
            ringout: 0,
        }
    }

    #[inline]
    fn process_sample(&mut self, l: &mut f32, r: &mut f32) {
        let (lo, ro) = self.tone_filter.process_sample_stereo(*l, *r);
        *l = lo;
        *r = ro;
        // (sic) both channels go through level-detector channel 0, as upstream
        let level_l = self.level_detector.process_sample(*l, 0);
        let level_r = self.level_detector.process_sample(*r, 0);
        *l = l.tanh() * level_l;
        *r = r.tanh() * level_r;
    }

    fn set_params(&mut self, ctx: &FxCtx) {
        let storage = ctx.storage;
        let fx = &ctx.fx;

        // "Tone" param
        let mut cutoff = LOW_FREQ * (HIGH_FREQ / LOW_FREQ).powf(clamp01(fx.f(EXCITER_TONE)) as f64);
        let hi = storage.samplerate as f64 * 0.48;
        cutoff = if cutoff < 10.0 {
            10.0
        } else if hi < cutoff {
            hi
        } else {
            cutoff
        };
        let omega_factor = storage.samplerate_inv as f64 * 2.0 * PI / self.os.os_ratio() as f64;
        self.tone_filter.coeff_hp(cutoff * omega_factor, Q_VAL);

        // "Drive" param
        let drive_makeup = 0.2f32.powf(1.0 - clamp01(fx.f(EXCITER_TONE)));
        let drive = 8.0 * clamp01(fx.f(EXCITER_DRIVE)).powf(1.5) * drive_makeup;
        self.drive_gain.set_target_smoothed(drive);

        // attack/release params
        let mut attack_ms = 2.0f32.powf(comp_attack_display_b() * fx.f(EXCITER_ATT));
        let mut release_ms = 10.0 * 2.0f32.powf(comp_release_display_b() * fx.f(EXCITER_REL));

        attack_ms = limit_range(attack_ms, 2.5, 40.0);
        release_ms = limit_range(release_ms, 25.0, 400.0);

        self.level_detector.set_attack_time(attack_ms);
        self.level_detector.set_release_time(release_ms);

        // "Mix" param
        self.wet_gain
            .set_target_smoothed(clamp01(fx.f(EXCITER_MIX)));
    }

    pub fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[EXCITER_DRIVE].set_type_with_label(Ct::percent, "Drive");
        p[EXCITER_DRIVE].val_default.f = 0.5;
        p[EXCITER_TONE].set_type_with_label(Ct::percent, "Tone");
        p[EXCITER_TONE].val_default.f = 0.5;

        p[EXCITER_ATT].set_type_with_label(Ct::comp_attack_ms, "Attack");
        p[EXCITER_ATT].val_max.f = 20.0f32.log2() / comp_attack_display_b();
        p[EXCITER_ATT].val_min.f = 5.0f32.log2() / comp_attack_display_b();
        p[EXCITER_ATT].val_default.f = 0.5;

        p[EXCITER_REL].set_type_with_label(Ct::comp_release_ms, "Release");
        p[EXCITER_REL].val_max.f = 20.0f32.log2() / comp_release_display_b();
        p[EXCITER_REL].val_min.f = 5.0f32.log2() / comp_release_display_b();
        p[EXCITER_REL].val_default.f = 0.5;

        p[EXCITER_MIX].set_type_with_label(Ct::percent, "Mix");
        p[EXCITER_MIX].val_default.f = 0.5;
    }

    pub fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[EXCITER_DRIVE].val.f = 0.5;
        p[EXCITER_TONE].val.f = 0.5;
        p[EXCITER_ATT].val.f = 0.5;
        p[EXCITER_REL].val.f = 0.5;
        p[EXCITER_MIX].val.f = 0.5;
    }
}

impl Effect for ExciterEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.pending_init = false;
        self.tone_filter.suspend();
        self.tone_filter.coeff_hp(PI, Q_VAL);
        self.tone_filter.coeff_instantize();

        self.level_detector.reset(ctx.storage.samplerate as f64);
        self.os.reset();

        self.drive_gain.set_target(1.0);
        self.wet_gain.set_target(0.0);
    }

    fn process(&mut self, ctx: &FxCtx, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        if self.pending_init {
            self.init(ctx);
        }
        self.set_params(ctx);

        // copy dry signal
        self.dry_l = *l;
        self.dry_r = *r;

        self.drive_gain.multiply_2_blocks(l, r);
        self.os.upsample(l, r);

        for k in 0..self.os.up_block_size() {
            let mut a = self.os.left_up[k];
            let mut b = self.os.right_up[k];
            self.process_sample(&mut a, &mut b);
            self.os.left_up[k] = a;
            self.os.right_up[k] = b;
        }

        self.os.downsample(l, r);

        // dry/wet process
        self.wet_gain.multiply_2_blocks(l, r);
        for i in 0..BLOCK_SIZE {
            l[i] += self.dry_l[i];
            r[i] += self.dry_r[i];
        }
    }

    fn suspend(&mut self) {
        // upstream: suspend() { init(); } -- deferred to the next process() (needs the context)
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
