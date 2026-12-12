// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/SSESincDelayLine.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later). The sinc table is Surge's `sinctable` (identical to
//! `SurgeSincTableProvider::sinctable`), passed in at read time.
//! TODO(dedupe): move to core::bb.
use super::ops::sum_ps_to_ss;
use alloc::vec;
use alloc::vec::Vec;
use symp_riptide_core::consts::{FIRIPOL_M, FIRIPOL_N};

#[derive(Clone, Debug)]
pub struct SseSincDelayLine<const COMB: usize> {
    buffer: Vec<f32>,
    wp: usize,
}

impl<const COMB: usize> SseSincDelayLine<COMB> {
    pub fn new() -> Self {
        assert!(COMB.is_power_of_two());
        SseSincDelayLine {
            buffer: vec![0.0; COMB + FIRIPOL_N],
            wp: 0,
        }
    }
    #[inline]
    pub fn write(&mut self, f: f32) {
        self.buffer[self.wp] = f;
        self.buffer[self.wp + (self.wp < FIRIPOL_N) as usize * COMB] = f;
        self.wp = (self.wp + 1) & (COMB - 1);
    }
    #[inline]
    pub fn read(&self, sinctable: &[f32], delay: f32) -> f32 {
        // Out-of-range / non-finite delays are UB upstream (int overflow in the cast); clamp
        // them so the table index stays valid. In-range delays are unaffected.
        let delay = if delay.is_finite() && delay.abs() < 1.0e9 {
            delay
        } else if delay > 0.0 {
            1.0e9
        } else {
            0.0
        };
        let i_delay = super::ops::cvt_trunc(delay);
        let frac = delay - i_delay as f32;
        let sto = super::ops::cvt_trunc((1.0 - frac) * FIRIPOL_M as f32) as usize * FIRIPOL_N * 2;
        let rp = ((self.wp as i32)
            .wrapping_sub(i_delay)
            .wrapping_sub((FIRIPOL_N >> 1) as i32)
            & (COMB as i32 - 1)) as usize;
        let mut o = [0.0f32; 4];
        for q in 0..3 {
            for l in 0..4 {
                let v = self.buffer[rp + q * 4 + l] * sinctable[sto + q * 4 + l];
                o[l] = if q == 0 { v } else { o[l] + v };
            }
        }
        sum_ps_to_ss(o)
    }
    pub fn clear(&mut self) {
        self.buffer.iter_mut().for_each(|x| *x = 0.0);
        self.wp = 0;
    }
}
