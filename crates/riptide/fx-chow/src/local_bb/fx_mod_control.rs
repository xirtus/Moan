// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/FXModControl.h` as Surge's `ModControl`
//! (`FXModControl<BLOCK_SIZE, rnd_single>`), the block-rate FX LFO.
//! sst-basic-blocks: Copyright 2019-2026 Paul Walker and the Surge Synth Team, GPL-3.0-or-later.
// TODO(dedupe): move to core::bb
use super::lipol::Lipol;
use alloc::boxed::Box;
use alloc::vec;
use symp_riptide_core::bb::rng::SurgeRng;
use symp_riptide_core::consts::BLOCK_SIZE;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

const LFO_TABLE_SIZE: usize = 8192;
const LFO_TABLE_MASK: i32 = LFO_TABLE_SIZE as i32 - 1;

pub const MOD_SINE: i32 = 0;
pub const MOD_TRI: i32 = 1;
pub const MOD_SAW: i32 = 2;
pub const MOD_RAMP: i32 = 3;
pub const MOD_SQUARE: i32 = 4;
pub const MOD_NOISE: i32 = 5;
pub const MOD_SNH: i32 = 6;

pub struct FxModControl {
    pub samplerate: f32,
    pub samplerate_inv: f32,
    pub rng: SurgeRng,
    lfo_vals: [Lipol<true>; 4],
    depth_lerp: Lipol<true>,
    lfophase: f32,
    snh_tgt: [f32; 4],
    last_known_phases: [f32; 4],
    sine: Box<[f32]>,
}

impl FxModControl {
    /// `seed` stands in for the clock-seeded `sst::basic_blocks::dsp::RNG`.
    pub fn new(sr: f32, sri: f32, seed: u32) -> Self {
        let mut sine = vec![0.0f32; LFO_TABLE_SIZE].into_boxed_slice();
        for (i, s) in sine.iter_mut().enumerate() {
            *s = (2.0 * core::f64::consts::PI * i as f64 / 8192.0).sin() as f32;
        }
        FxModControl {
            samplerate: sr,
            samplerate_inv: sri,
            rng: SurgeRng::new(seed),
            lfo_vals: [Lipol::new(BLOCK_SIZE); 4],
            depth_lerp: Lipol::new(BLOCK_SIZE),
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
        let mut lforeset = [false; 4];
        let mut rndreset = [false; 4];
        let mut thisrate = rate.max(0.0);
        // In C++, lanes 1..3 of `thisphase` are read uninitialised in the rate == 0 S&H/noise
        // branch below (undefined behaviour); we give them lane 0's phase, which is the intent.
        let mut thisphase = [0.0f32; 4];
        let thiswidth = width.clamp(0.0, 1.0);

        if thisrate > 0.0 {
            self.lfophase = (self.lfophase + thisrate) % 1.0;
            thisphase[0] = self.lfophase + phase_offset;
        } else {
            thisphase = [phase_offset; 4];
            if mwave == MOD_NOISE || mwave == MOD_SNH {
                // rnd_single
                for i in 0..4 {
                    thisphase[i] *= 16.0;
                    if thisphase[i] as i32 != self.lfophase as i32 {
                        rndreset[i] = true;
                        self.lfophase = (thisphase[i] as i32) as f32;
                    }
                }
            }
        }

        let p0 = thisphase[0];
        for i in 0..4 {
            thisphase[i] = (p0 + i as f32 * thiswidth * 0.25) % 1.0;
            self.last_known_phases[i] = thisphase[i];
        }

        for i in 0..4 {
            if (thisrate > 0.0 && thisphase[i] - thisrate <= 0.0)
                || (thisrate == 0.0 && rndreset[i])
            {
                lforeset[i] = true;
            }
        }

        match mwave {
            MOD_SINE => {
                for i in 0..4 {
                    let ps = thisphase[i] * LFO_TABLE_SIZE as f32;
                    let psi = ps as i32;
                    let psn = (psi + 1) & LFO_TABLE_MASK;
                    let psf = ps - psi as f32;
                    let v = self.sine[(psi & LFO_TABLE_MASK) as usize];
                    let vn = self.sine[psn as usize];
                    self.lfo_vals[i].new_value(v * (1.0 - psf) + psf * vn);
                }
            }
            MOD_TRI => {
                for i in 0..4 {
                    let p = thisphase[i];
                    self.lfo_vals[i].new_value(2.0 * (2.0 * p - 1.0).abs() - 1.0);
                }
            }
            MOD_SAW | MOD_RAMP => {
                const SAW_CUT: f32 = 0.98;
                for i in 0..4 {
                    let p = thisphase[i];
                    let rise = (p / SAW_CUT) * 2.0 - 1.0;
                    let fall = 2.0 * (1.0 - (p - SAW_CUT) / (1.0 - SAW_CUT)) - 1.0;
                    let s = if p > SAW_CUT { fall } else { rise };
                    self.lfo_vals[i].new_value(if mwave == MOD_RAMP { -s } else { s });
                }
            }
            MOD_SQUARE => {
                const SQUARE_CUT: f32 = 0.01;
                const HALF: f32 = 0.5;
                let before_half = HALF - SQUARE_CUT;
                let before_one = 1.0 - SQUARE_CUT;
                let m = 1.0 / SQUARE_CUT;
                let negm = m * -1.0;
                for i in 0..4 {
                    let p = thisphase[i];
                    let mask_a = p < before_half;
                    let mask_b = !mask_a && p <= HALF;
                    let mask_c = p > HALF && p < before_one;
                    let mask_d = p >= before_one;
                    let mut sq = 0.0f32;
                    if mask_a {
                        sq = 1.0;
                    }
                    if mask_b {
                        sq = negm * p + m / 2.0;
                    }
                    if mask_c {
                        sq = -1.0;
                    }
                    if mask_d {
                        sq = (m * p - m) + 1.0;
                    }
                    self.lfo_vals[i].new_value(sq);
                }
            }
            MOD_SNH => {
                for i in 0..4 {
                    if lforeset[i] {
                        self.snh_tgt[i] = self.rng.unifpm1();
                    }
                    self.lfo_vals[i].new_value(self.snh_tgt[i]);
                }
            }
            MOD_NOISE => {
                // thisphase * 0.98 prevents a glitch when LFO rate is disabled
                // and phase offset is 1, which constantly retriggers S&G
                thisrate = if rate == 0.0 {
                    thisphase[0] * 0.98
                } else {
                    thisrate
                };
                for i in 0..4 {
                    if lforeset[i] {
                        self.snh_tgt[i] = self.rng.unifpm1();
                    }
                    let nv = self.snh_tgt[i];
                    let cv = self.lfo_vals[i].v;
                    let inc = (nv - cv) * thisrate * 2.0;
                    if thisrate >= 0.98 {
                        self.lfo_vals[i].new_value(nv);
                    } else {
                        self.lfo_vals[i].new_value((cv + inc).clamp(-1.0, 1.0));
                    }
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
    pub fn process(&mut self) {
        for l in self.lfo_vals.iter_mut() {
            l.process();
        }
        self.depth_lerp.process();
    }

    pub fn get_last_phase(&self) -> [f32; 4] {
        self.last_known_phases
    }
}
