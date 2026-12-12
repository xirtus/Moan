// SPDX-License-Identifier: GPL-3.0-or-later
//! Effect interface: the Rust form of Surge XT `Effect` (`dsp/Effect.h`).
//!
//! Effects are created when a patch or the FX type changes (not per note), so they **may
//! allocate in `new`** (delay lines etc.), but `process*` must be allocation-free.
use crate::consts::*;
use crate::params::{FxParams, Parameter};
use crate::storage::Storage;

/// Surge `max_delay_length`.
pub const MAX_DELAY_LENGTH: usize = 1 << 18;
/// Surge `slowrate`.
pub const SLOWRATE: usize = 8;
pub const SLOWRATE_M1: usize = SLOWRATE - 1;

#[derive(Clone, Copy)]
pub struct FxCtx<'a> {
    pub storage: &'a Storage,
    /// Static params (flags) + this block's modulated values (`f[i]` / `pd_int[i]`).
    pub fx: FxParams<'a>,
}

pub trait Effect: Send {
    /// Surge `init()` (called once after creation and on reset).
    fn init(&mut self, ctx: &FxCtx);
    /// Surge `process(dataL, dataR)`: in-place on one block.
    fn process(&mut self, ctx: &FxCtx, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]);
    /// Surge `process_only_control()`.
    fn process_only_control(&mut self, _ctx: &FxCtx) {}
    /// Surge `suspend()`.
    fn suspend(&mut self) {}
    /// Surge `sampleRateReset()`.
    fn sample_rate_reset(&mut self, _ctx: &FxCtx) {}
    /// Surge `get_ringout_decay()`: blocks of silence after which processing stops; -1 = never.
    fn get_ringout_decay(&self) -> i32 {
        -1
    }
    /// Ringout counter storage for the default [`Effect::process_ringout`].
    fn ringout_mut(&mut self) -> &mut i32;
    /// Surge `process_ringout`: returns true if output is present.
    fn process_ringout(&mut self, ctx: &FxCtx, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE], indata_present: bool) -> bool {
        let d = self.get_ringout_decay();
        let ro = self.ringout_mut();
        if indata_present {
            *ro = 0;
        } else {
            *ro = ro.saturating_add(1);
        }
        let ro = *ro;
        if d < 0 || ro < d || ro == 0 {
            self.process(ctx, l, r);
            true
        } else {
            self.process_only_control(ctx);
            false
        }
    }
}

/// Static per-effect hooks (Surge's `init_ctrltypes`, `init_default_values`,
/// `handleStreamingMismatches`, acting on the slot's 12 `FxStorage::p` params).
pub trait EffectStatics {
    /// Surge `init_ctrltypes()`: set ctrltype + label (and posy-irrelevant) of p0..p11.
    /// Call [`reset_ctrltypes`] first, as Surge's base `Effect::init_ctrltypes` does.
    fn init_ctrltypes(params: &mut [Parameter; N_FX_PARAMS]);
    /// Surge `init_default_values()`.
    fn init_default_values(params: &mut [Parameter; N_FX_PARAMS]);
    /// Surge `handleStreamingMismatches`.
    fn handle_streaming_mismatches(_params: &mut [Parameter; N_FX_PARAMS], _streaming_revision: i32, _current_revision: i32) {}
}

/// Surge base `Effect::init_ctrltypes`: all params modulateable, ctrltype none.
pub fn reset_ctrltypes(params: &mut [Parameter; N_FX_PARAMS]) {
    for p in params.iter_mut() {
        p.modulateable = true;
        p.set_type(crate::ctrltypes::Ct::none);
        p.label = "-";
    }
}

/// Factory signature every fx crate exports: `fn spawn(fx_type, storage) -> Option<Box<dyn Effect>>`.
pub type SpawnEffect = fn(crate::consts::FxType, &Storage) -> Option<alloc::boxed::Box<dyn Effect>>;
