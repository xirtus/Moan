// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/FXModControl.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later), `RandomBehavior = rnd_dual_stereo` (the default, and the
//! only behaviour the effects in this crate instantiate), internal sine table.
//! TODO(dedupe): move to core::bb.
use super::lipol::Lipol;
use super::simple_lfo::SstRng;
use alloc::boxed::Box;
use alloc::vec;
use core::f64::consts::PI;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const MOD_SINE: i32 = 0;
pub const MOD_TRI: i32 = 1;
pub const MOD_SAW: i32 = 2;
pub const MOD_RAMP: i32 = 3;
pub const MOD_SQUARE: i32 = 4;
pub const MOD_NOISE: i32 = 5;
pub const MOD_SNH: i32 = 6;

const LFO_TABLE_SIZE: usize = 8192;
const LFO_TABLE_MASK: i32 = 8191;

/// C `fmodf` for finite values.
#[inline]
pub fn fmodf(x: f32, y: f32) -> f32 {
    (x as f64 % y as f64) as f32
}

#[derive(Clone, Debug)]
pub struct FxModControl<const BS: usize> {
    pub samplerate: f32,
    pub samplerate_inv: f32,
    pub rng: SstRng,
    lfo_vals: [Lipol<true>; 4],
    depth_lerp: Lipol<true>,
    lfophase: f32,
    snh_tgt: [f32; 4],
    last_known_phases: [f32; 4],
    sine: Box<[f32]>,
}

impl<const BS: usize> FxModControl<BS> {
    pub fn new(sr: f32, sri: f32, rng_seed: u32) -> Self {
        let mut sine = vec![0.0f32; LFO_TABLE_SIZE].into_boxed_slice();
        for (i, s) in sine.iter_mut().enumerate() {
            *s = (2.0 * PI * i as f64 / 8192.0).sin() as f32;
        }
        FxModControl {
            samplerate: sr,
            samplerate_inv: sri,
            rng: SstRng::new(rng_seed),
            lfo_vals: [Lipol::new(BS); 4],
            depth_lerp: Lipol::new(BS),
            lfophase: 0.0,
            snh_tgt: [0.0; 4],
            last_known_phases: [0.0; 4],
            sine,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f64) {
        self.samplerate = sr as f32;
        self.samplerate_inv = (1.0 / sr) as f32;
    }

    pub fn process_start_of_block(
        &mut self,
        mwave: i32,
        rate: f32,
        depth: f32,
        phase_offset: f32,
        width: f32,
    ) {
        let mut rndreset0 = false;
        let mut lforeset0 = false;
        let thisrate = rate.max(0.0);
        let mut thisphase = [0.0f32; 4];
        let mut thiswidth = width.clamp(0.0, 1.0);
        if thisrate > 0.0 {
            self.lfophase = ((self.lfophase + thisrate) as f64 % 1.0) as f32;
            thisphase[0] = self.lfophase + phase_offset;
        } else {
            thisphase[0] = phase_offset;
            if mwave == MOD_NOISE || mwave == MOD_SNH {
                thisphase[0] *= 16.0;
                if thisphase[0] as i32 != self.lfophase as i32 {
                    rndreset0 = true;
                    self.lfophase = (thisphase[0] as i32) as f32;
                }
            }
        }
        let p0 = thisphase[0];
        for i in 0..4 {
            thisphase[i] = fmodf(p0 + i as f32 * thiswidth * 0.25, 1.0);
            self.last_known_phases[i] = thisphase[i];
        }
        if (thisrate > 0.0 && thisphase[0] - thisrate <= 0.0) || (thisrate == 0.0 && rndreset0) {
            lforeset0 = true;
        }
        let one = 1.0f32;
        let two = 2.0f32;
        match mwave {
            MOD_SINE => {
                let mut res = [0.0f32; 4];
                for i in 0..4 {
                    let ps = thisphase[i] * LFO_TABLE_SIZE as f32;
                    let psi = super::ops::cvt_trunc(ps);
                    let psn = (psi.wrapping_add(1)) & LFO_TABLE_MASK;
                    let psf = ps - psi as f32;
                    // Out-of-range indices are undefined behaviour upstream; mask them here.
                    let v = self.sine[(psi & LFO_TABLE_MASK) as usize];
                    let vn = self.sine[psn as usize];
                    res[i] = v * (one - psf) + psf * vn;
                }
                for i in 0..4 {
                    self.lfo_vals[i].new_value(res[i]);
                }
            }
            MOD_TRI => {
                for i in 0..4 {
                    let r = two * (two * thisphase[i] - one).abs() - one;
                    self.lfo_vals[i].new_value(r);
                }
            }
            MOD_SAW | MOD_RAMP => {
                let saw_cut = 0.98f32;
                for i in 0..4 {
                    let p = thisphase[i];
                    let rise = (p / saw_cut) * two - one;
                    let fall = two * (one - (p - saw_cut) / (one - saw_cut)) - one;
                    let r = if p > saw_cut { fall } else { rise };
                    self.lfo_vals[i].new_value(if mwave == MOD_RAMP { -r } else { r });
                }
            }
            MOD_SQUARE => {
                let square_cut = 0.01f32;
                let half = 0.5f32;
                let before_half = half - square_cut;
                let before_one = one - square_cut;
                let m = one / square_cut;
                let negm = m * -1.0;
                for i in 0..4 {
                    let p = thisphase[i];
                    let mask_a = p < before_half;
                    let mask_b = !mask_a && p <= half;
                    let mask_c = p > half && p < before_one;
                    let mask_d = p >= before_one;
                    let mut sq = 0.0f32;
                    if mask_a {
                        sq = one;
                    }
                    if mask_b {
                        sq = negm * p + m / two;
                    }
                    if mask_c {
                        sq = -1.0;
                    }
                    if mask_d {
                        sq = m * p - m + one;
                    }
                    self.lfo_vals[i].new_value(sq);
                }
            }
            MOD_SNH => {
                if lforeset0 {
                    for i in 0..4 {
                        self.snh_tgt[i] = self.rng.unif_pm1();
                    }
                }
                thiswidth = thiswidth * thiswidth * thiswidth;
                let wih = (thiswidth * -1.0 + 1.0) * 0.5;
                let mut i = 0;
                while i <= 2 {
                    let diff = wih * (self.snh_tgt[i + 1] - self.snh_tgt[i]);
                    let nv_l = self.snh_tgt[i] + diff;
                    let nv_r = self.snh_tgt[i + 1] - diff;
                    self.lfo_vals[i].new_value(nv_l);
                    self.lfo_vals[i + 1].new_value(nv_r);
                    i += 2;
                }
            }
            MOD_NOISE => {
                let thisrate = if rate == 0.0 {
                    thisphase[0] * 0.98
                } else {
                    thisrate
                };
                if lforeset0 {
                    for i in 0..4 {
                        self.snh_tgt[i] = self.rng.unif_pm1();
                    }
                }
                thiswidth = thiswidth * thiswidth * thiswidth;
                let wih = (thiswidth * -1.0 + 1.0) * 0.5;
                let mut i = 0;
                while i <= 2 {
                    let diff = wih * (self.snh_tgt[i + 1] - self.snh_tgt[i]);
                    let nv_l = self.snh_tgt[i] + diff;
                    let nv_r = self.snh_tgt[i + 1] - diff;
                    let cv_l = self.lfo_vals[i].v;
                    let cv_r = self.lfo_vals[i + 1].v;
                    let inc_l = (nv_l - cv_l) * thisrate * 2.0;
                    let inc_r = (nv_r - cv_r) * thisrate * 2.0;
                    if thisrate >= 0.98 {
                        self.lfo_vals[i].new_value(nv_l);
                        self.lfo_vals[i + 1].new_value(nv_r);
                    } else {
                        self.lfo_vals[i].new_value((cv_l + inc_l).clamp(-1.0, 1.0));
                        self.lfo_vals[i + 1].new_value((cv_r + inc_r).clamp(-1.0, 1.0));
                    }
                    i += 2;
                }
            }
            _ => {}
        }
        self.depth_lerp.new_value(depth);
    }

    #[inline]
    pub fn value(&self) -> f32 {
        self.lfo_vals[0].v * self.depth_lerp.v
    }
    #[inline]
    pub fn value_stereo(&self) -> [f32; 2] {
        [
            self.lfo_vals[0].v * self.depth_lerp.v,
            self.lfo_vals[1].v * self.depth_lerp.v,
        ]
    }
    #[inline]
    pub fn value_quad(&self) -> [f32; 4] {
        let d = self.depth_lerp.v;
        [
            self.lfo_vals[0].v * d,
            self.lfo_vals[1].v * d,
            self.lfo_vals[2].v * d,
            self.lfo_vals[3].v * d,
        ]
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
