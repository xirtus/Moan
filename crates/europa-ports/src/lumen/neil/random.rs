// SPDX-License-Identifier: MIT
//! `stmlib::Random` of the Parable plugin. Cardinal renames the stmlib namespace per plugin,
//! so this LCG is separate from the one shared by the Audible Instruments ports.

use core::sync::atomic::{AtomicU32, Ordering};

pub struct Random;

static RNG_STATE: AtomicU32 = AtomicU32::new(0x21);

impl Random {
    #[inline]
    pub fn get_word() -> u32 {
        let s = RNG_STATE.load(Ordering::Relaxed).wrapping_mul(1664525).wrapping_add(1013904223);
        RNG_STATE.store(s, Ordering::Relaxed);
        s
    }
    #[inline]
    pub fn get_sample() -> i16 {
        (Self::get_word() >> 16) as i16
    }
    #[inline]
    pub fn get_float() -> f32 {
        Self::get_word() as f32 / 4294967296.0
    }
}
