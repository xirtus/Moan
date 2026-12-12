// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/FXModControl.h` (`FXModControl<BLOCK_SIZE, rnd_single>`)
//! and `dsp/SSESincDelayLine.h`. Copyright the Surge Synth Team.
//!
//! Only the deterministic shapes are ported (sine, triangle, saw, ramp, square); the noise and
//! sample-and-hold shapes need the sst RNG and are not used by the effects in this crate.
// TODO(dedupe): move to core::bb

use alloc::boxed::Box;
use alloc::vec;
use symp_riptide_core::consts::{FIRIPOL_M, FIRIPOL_N};
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use super::lipol::Lipol;

const LFO_TABLE_SIZE: usize = 8192;
const LFO_TABLE_MASK: i32 = (LFO_TABLE_SIZE - 1) as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModWave {
    Sine = 0,
    Tri,
    Saw,
    Ramp,
    Square,
}

pub struct FxModControl {
    pub samplerate: f32,
    pub samplerate_inv: f32,
    lfo_vals: [Lipol<true>; 4],
    depth_lerp: Lipol<true>,
    lfophase: f32,
    last_known_phases: [f32; 4],
    sine: Box<[f32]>,
}

impl Default for FxModControl {
    fn default() -> Self {
        Self::new()
    }
}

impl FxModControl {
    pub fn new() -> Self {
        let mut sine = vec![0.0f32; LFO_TABLE_SIZE].into_boxed_slice();
        for (i, v) in sine.iter_mut().enumerate() {
            *v = libm_sin(2.0 * core::f64::consts::PI * i as f64 / LFO_TABLE_SIZE as f64) as f32;
        }
        Self {
            samplerate: 0.0,
            samplerate_inv: 0.0,
            lfo_vals: [Lipol::new(); 4],
            depth_lerp: Lipol::new(),
            lfophase: 0.0,
            last_known_phases: [0.0; 4],
            sine,
        }
    }

    pub fn process_start_of_block(
        &mut self,
        mwave: ModWave,
        rate: f32,
        depth: f32,
        phase_offset: f32,
        width: f32,
    ) {
        let thisrate = rate.max(0.0);
        let thiswidth = width.clamp(0.0, 1.0);
        let mut thisphase = [0.0f32; 4];
        if thisrate > 0.0 {
            self.lfophase = ((self.lfophase + thisrate) as f64 % 1.0) as f32;
            thisphase[0] = self.lfophase + phase_offset;
        } else {
            thisphase[0] = phase_offset;
        }
        // upstream wraps lane 0 in place first, so lanes 1..3 offset the wrapped phase
        for i in 0..4 {
            thisphase[i] = (thisphase[0] + i as f32 * thiswidth * 0.25) % 1.0;
            self.last_known_phases[i] = thisphase[i];
        }
        let mut res = [0.0f32; 4];
        match mwave {
            ModWave::Sine => {
                for i in 0..4 {
                    let ps = thisphase[i] * LFO_TABLE_SIZE as f32;
                    let psi = ps as i32; // cvttps
                    let psn = (psi + 1) & LFO_TABLE_MASK;
                    let psf = ps - psi as f32;
                    let v = self.sine[(psi & LFO_TABLE_MASK) as usize];
                    let vn = self.sine[psn as usize];
                    res[i] = v * (1.0 - psf) + psf * vn;
                }
            }
            ModWave::Tri => {
                for i in 0..4 {
                    res[i] = 2.0 * (2.0 * thisphase[i] - 1.0).abs() - 1.0;
                }
            }
            ModWave::Saw | ModWave::Ramp => {
                let cut = 0.98f32;
                for i in 0..4 {
                    let p = thisphase[i];
                    let rise = (p / cut) * 2.0 - 1.0;
                    let fall = 2.0 * (1.0 - (p - cut) / (1.0 - cut)) - 1.0;
                    let v = if p > cut { fall } else { rise };
                    res[i] = if mwave == ModWave::Ramp { -v } else { v };
                }
            }
            ModWave::Square => {
                let sq_cut = 0.01f32;
                let before_half = 0.5 - sq_cut;
                let before_one = 1.0 - sq_cut;
                let m = 1.0 / sq_cut;
                for i in 0..4 {
                    let p = thisphase[i];
                    let mut v = 0.0f32;
                    if p < before_half {
                        v = 1.0;
                    }
                    if !(p < before_half) && p <= 0.5 {
                        v = -m * p + m / 2.0;
                    }
                    if p > 0.5 && p < before_one {
                        v = -1.0;
                    }
                    if p >= before_one {
                        v = m * p - m + 1.0;
                    }
                    res[i] = v;
                }
            }
        }
        for i in 0..4 {
            self.lfo_vals[i].new_value(res[i]);
        }
        self.depth_lerp.new_value(depth);
    }

    #[inline]
    pub fn value(&self) -> f32 {
        self.lfo_vals[0].v * self.depth_lerp.v
    }

    #[inline]
    pub fn process(&mut self) {
        for l in self.lfo_vals.iter_mut() {
            l.process();
        }
        self.depth_lerp.process();
    }

    pub fn last_phase(&self) -> [f32; 4] {
        self.last_known_phases
    }
}

#[inline]
fn libm_sin(x: f64) -> f64 {
    x.sin()
}

/// `SSESincDelayLine<COMB_SIZE>`: 12-tap windowed-sinc fractional delay.
pub struct SincDelayLine {
    buffer: Box<[f32]>,
    size: usize,
    wp: usize,
}

impl SincDelayLine {
    pub fn new(size: usize) -> Self {
        debug_assert!(size.is_power_of_two());
        Self {
            buffer: vec![0.0f32; size + FIRIPOL_N].into_boxed_slice(),
            size,
            wp: 0,
        }
    }

    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.wp = 0;
    }

    #[inline]
    pub fn write(&mut self, f: f32) {
        self.buffer[self.wp] = f;
        self.buffer[self.wp + if self.wp < FIRIPOL_N { self.size } else { 0 }] = f;
        self.wp = (self.wp + 1) & (self.size - 1);
    }

    /// `read(delay)` with `sinctable` the storage's `sinctable` (rows of `2 * FIRipol_N`).
    #[inline]
    pub fn read(&self, sinctable: &[f32], delay: f32) -> f32 {
        let i_delay = delay as i32;
        let frac = delay - i_delay as f32;
        let off = (((1.0 - frac) * FIRIPOL_M as f32) as i32 as usize) * FIRIPOL_N * 2;
        let rp = ((self.wp as i32 - i_delay - (FIRIPOL_N as i32 >> 1)) & (self.size as i32 - 1))
            as usize;
        let b = &self.buffer[rp..rp + 12];
        let st = &sinctable[off..off + 12];
        let mut o = [0.0f32; 4];
        for k in 0..4 {
            o[k] = b[k] * st[k];
        }
        for k in 0..4 {
            o[k] += b[4 + k] * st[4 + k];
        }
        for k in 0..4 {
            o[k] += b[8 + k] * st[8 + k];
        }
        (o[0] + o[2]) + (o[1] + o[3])
    }
}
