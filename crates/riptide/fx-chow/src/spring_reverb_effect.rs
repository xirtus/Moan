// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/SpringReverbEffect.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury).
//!
//! A spring reverb emulation based loosely on Välimäki, Parker & Abel, "Parametric spring
//! reverberation effect" (JAES 2010) and Parker, "Efficient Dispersion Generation Structures for
//! Spring Reverb Emulation" (EURASIP 2011). Original:
//! <https://github.com/Chowdhury-DSP/BYOD/tree/main/src/processors/other/spring_reverb>.
//!
//! Parameter groups (Surge `group_label` / ypos):
//! - "Reverb" (ypos 1): Size, Decay, Reflections, HF Damping
//! - "Modulation" (ypos 11): Spin, Chaos, Knock
//! - "Output" (ypos 19): Mix
use crate::local_bb::clamp01;
use crate::local_bb::lipol::LipolPs;
use crate::spring_reverb::spring_reverb_proc::{Params, SpringReverbProc};
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::fx::{reset_ctrltypes, Effect, FxCtx};
use symp_riptide_core::{Ct, Parameter, Storage};

pub const SPRING_REVERB_SIZE: usize = 0;
pub const SPRING_REVERB_DECAY: usize = 1;
pub const SPRING_REVERB_REFLECTIONS: usize = 2;
pub const SPRING_REVERB_DAMPING: usize = 3;
pub const SPRING_REVERB_SPIN: usize = 4;
pub const SPRING_REVERB_CHAOS: usize = 5;
pub const SPRING_REVERB_KNOCK: usize = 6;
pub const SPRING_REVERB_MIX: usize = 7;
pub const SPRING_REVERB_NUM_CTRLS: usize = 8;

pub const GROUP_LABELS: [(&str, i32); 3] = [("Reverb", 1), ("Modulation", 11), ("Output", 19)];

pub struct SpringReverbEffect {
    proc_: SpringReverbProc,
    mix: LipolPs,
    /// declared upstream but never used
    #[allow(dead_code)]
    makeup: LipolPs,
    l: [f32; BLOCK_SIZE],
    r: [f32; BLOCK_SIZE],
    pending_init: bool,
    ringout: i32,
}

impl SpringReverbEffect {
    pub fn new(storage: &Storage) -> Self {
        let mut proc_ = SpringReverbProc::new(storage.rand_u32());
        // allocate every delay line now; init() then only clears them
        proc_.prepare(storage.samplerate, BLOCK_SIZE);
        SpringReverbEffect {
            proc_,
            mix: LipolPs::new(),
            makeup: LipolPs::new(),
            l: [0.0; BLOCK_SIZE],
            r: [0.0; BLOCK_SIZE],
            pending_init: false,
            ringout: 0,
        }
    }

    pub fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[SPRING_REVERB_SIZE].set_type_with_label(Ct::percent, "Size");
        p[SPRING_REVERB_SIZE].val_default.f = 0.5;
        p[SPRING_REVERB_DECAY].set_type_with_label(Ct::spring_decay, "Decay");
        p[SPRING_REVERB_DECAY].val_default.f = 0.5;
        p[SPRING_REVERB_REFLECTIONS].set_type_with_label(Ct::percent, "Reflections");
        p[SPRING_REVERB_REFLECTIONS].val_default.f = 1.0;
        p[SPRING_REVERB_DAMPING].set_type_with_label(Ct::percent, "HF Damping");
        p[SPRING_REVERB_DAMPING].val_default.f = 0.5;

        p[SPRING_REVERB_SPIN].set_type_with_label(Ct::percent, "Spin");
        p[SPRING_REVERB_SPIN].val_default.f = 0.5;
        p[SPRING_REVERB_CHAOS].set_type_with_label(Ct::percent, "Chaos");
        p[SPRING_REVERB_CHAOS].val_default.f = 0.0;
        // float toggle so that it can be modulated
        p[SPRING_REVERB_KNOCK].set_type_with_label(Ct::float_toggle, "Knock");
        p[SPRING_REVERB_KNOCK].val_default.f = 0.0;

        p[SPRING_REVERB_MIX].set_type_with_label(Ct::percent, "Mix");
        p[SPRING_REVERB_MIX].val_default.f = 0.5;
    }

    pub fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[SPRING_REVERB_SIZE].val.f = 0.5;
        p[SPRING_REVERB_DECAY].val.f = 0.5;
        p[SPRING_REVERB_REFLECTIONS].val.f = 1.0;
        p[SPRING_REVERB_DAMPING].val.f = 0.5;
        p[SPRING_REVERB_SPIN].val.f = 0.5;
        p[SPRING_REVERB_CHAOS].val.f = 0.0;
        p[SPRING_REVERB_KNOCK].val.f = 0.0;
        p[SPRING_REVERB_MIX].val.f = 0.5;
    }
}

impl Effect for SpringReverbEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.pending_init = false;
        self.proc_.prepare(ctx.storage.samplerate, BLOCK_SIZE);
        self.mix.set_target(1.0);
        self.mix.instantize();
    }

    fn process(&mut self, ctx: &FxCtx, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        if self.pending_init {
            self.init(ctx);
        }
        let fx = &ctx.fx;
        let params = Params {
            size: clamp01(fx.f(SPRING_REVERB_SIZE)),
            decay: clamp01(fx.f(SPRING_REVERB_DECAY)),
            reflections: clamp01(fx.f(SPRING_REVERB_REFLECTIONS)),
            spin: clamp01(fx.f(SPRING_REVERB_SPIN)),
            damping: clamp01(fx.f(SPRING_REVERB_DAMPING)),
            chaos: clamp01(fx.f(SPRING_REVERB_CHAOS)),
            shake: fx.f(SPRING_REVERB_KNOCK) > 0.5,
        };
        self.proc_.set_params(&params, BLOCK_SIZE);

        self.l = *l;
        self.r = *r;

        self.proc_
            .process_block(&mut self.l, &mut self.r, BLOCK_SIZE);

        self.mix
            .set_target_smoothed(clamp01(fx.f(SPRING_REVERB_MIX)));
        self.mix.fade_2_blocks_inplace(l, &self.l, r, &self.r);
    }

    fn suspend(&mut self) {
        // upstream: suspend() { init(); } -- deferred to the next process() (needs the context)
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
