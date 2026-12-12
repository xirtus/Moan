// SPDX-License-Identifier: GPL-3.0-or-later
//! Oscillator interface: the Rust form of Surge XT `Oscillator` (`dsp/oscillators/OscillatorBase.h`).
//!
//! Each oscillator crate exposes, per algorithm, a type implementing [`Oscillator`] plus the
//! static hooks in [`OscillatorStatics`]. Oscillators must be **allocation-free**: `new` and
//! every method may not touch the heap (fixed-size arrays only), because voices construct them
//! on the audio thread (Surge uses placement-new into a per-voice buffer for the same reason).
use crate::consts::*;
use crate::params::{OscParams, Parameter};
use crate::storage::Storage;

/// Everything an oscillator can read during a call.
#[derive(Clone, Copy)]
pub struct OscCtx<'a> {
    pub storage: &'a Storage,
    pub osc: OscParams<'a>,
}

pub trait Oscillator: Send {
    /// Surge `init(pitch, is_display, nonzero_init_drift)`.
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nonzero_init_drift: bool);
    /// Surge `retrigger`: default re-inits when `reset_phase`.
    fn retrigger(&mut self, ctx: &OscCtx, pitch: f32, nonzero_init_drift: bool, reset_phase: bool) {
        if reset_phase {
            self.init(ctx, pitch, false, nonzero_init_drift);
        }
    }
    /// Surge `process_block(pitch, drift, stereo, FM, FMdepth)`. `fm` is the modulator's
    /// output buffer when FM is on (Surge `master_osc`), `None` otherwise.
    fn process_block(&mut self, ctx: &OscCtx, pitch: f32, drift: f32, stereo: bool, fm: Option<&[f32; BLOCK_SIZE_OS]>, fm_depth: f32);
    /// Left (or mono) output of the last block.
    fn output(&self) -> &[f32; BLOCK_SIZE_OS];
    /// Right output of the last block (equal to `output` when not stereo).
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS];
    /// Surge `setGate`.
    fn set_gate(&mut self, _gate: bool) {}
}

/// Static, per-algorithm hooks (Surge's virtual `init_ctrltypes`, `init_default_values`,
/// `init_extra_config`, `handleStreamingMismatches`, which in C++ act on `OscillatorStorage`).
///
/// `params` is the oscillator's 12-param block: type, octave, pitch, p0..p6, keytrack,
/// retrigger (see `params::sid`). Hooks only touch `params[OSC_P0 .. OSC_P0+7]` unless the
/// C++ touches others.
pub trait OscillatorStatics {
    /// Surge `init_ctrltypes(scene, oscnum)`: set ctrltype + label of p0..p6.
    fn init_ctrltypes(params: &mut [Parameter], scene: usize, oscnum: usize);
    /// Surge `init_default_values`.
    fn init_default_values(params: &mut [Parameter]);
    /// Surge `init_extra_config`: returns number of extra floats used.
    fn init_extra_config(_extra: &mut [f32; 16]) -> usize {
        0
    }
    /// Surge `handleStreamingMismatches(streamingRevision, currentSynthStreamingRevision)`.
    fn handle_streaming_mismatches(_params: &mut [Parameter], _streaming_revision: i32, _current_revision: i32) {}
}
