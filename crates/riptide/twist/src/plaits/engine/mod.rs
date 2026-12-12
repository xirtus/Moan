// SPDX-License-Identifier: GPL-3.0-or-later
//! Ports of `plaits/dsp/engine/*` (Copyright 2016 Emilie Gillet, MIT licence): the 16
//! synthesis engines of the first Plaits bank, plus the engine interface from `engine.h`.
use super::stmlib::{BufferAllocator, RamPtr};
use super::EngineParameters;

pub mod additive_engine;
pub mod bass_drum_engine;
pub mod chord_engine;
pub mod fm_engine;
pub mod grain_engine;
pub mod hi_hat_engine;
pub mod modal_engine;
pub mod noise_engine;
pub mod particle_engine;
pub mod snare_drum_engine;
pub mod speech_engine;
pub mod string_engine;
pub mod swarm_engine;
pub mod virtual_analog_engine;
pub mod waveshaping_engine;
pub mod wavetable_engine;

/// `plaits::Engine`. Scratch memory comes from the voice's shared RAM: `init` lays out the
/// engine's regions with the allocator (which the voice frees before each engine, so all
/// engines alias the same bytes) and `reset` re-initialises them when the engine becomes
/// active. `out` / `aux` are the voice's own buffers, never shared RAM.
pub trait Engine {
    fn init(&mut self, allocator: &mut BufferAllocator, ram: RamPtr);
    fn reset(&mut self, ram: RamPtr);
    fn render(
        &mut self,
        parameters: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        already_enveloped: &mut bool,
        ram: RamPtr,
    );
}

/// Scratch buffer of `kMaxBlockSize` floats at `offset` in shared RAM.
///
/// # Safety
/// The region must have been allocated by the active engine and not be otherwise borrowed.
#[inline(always)]
pub(crate) unsafe fn temp<'a>(ram: RamPtr, offset: usize) -> &'a mut [f32] {
    ram.f32s(offset, super::K_MAX_BLOCK_SIZE)
}
