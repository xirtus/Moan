// SPDX-License-Identifier: MIT
//! Oliverb: modulated Griesinger/Dattorro reverb with pitch-shifted feedback, from the Clouds
//! "parasites" firmware (Copyright 2014 Emilie Gillet / Matthias Puech, MIT).

use alloc::vec;
use alloc::vec::Vec;

use super::fx::{layout, Bit16, DelayLine, FxEngine};
use super::random::Random;
use super::resources::{LUT_RAISED_COS, LUT_WINDOW};
use super::FloatFrame;
use crate::lumen::stmlib::*;

const OSCILLATION_MINIMUM_GAP: f32 = 0.3;

/// `clouds::RandomOscillator`: smooth random walk between alternating targets.
#[derive(Clone, Copy, Default)]
pub struct RandomOscillator {
    phase: f32,
    phase_increment: f32,
    value: f32,
    next_value: f32,
    direction: bool,
}

impl RandomOscillator {
    pub fn init(&mut self) {
        self.value = 0.0;
        self.next_value = Random::get_float() * 2.0 - 1.0;
    }
    pub fn set_slope(&mut self, slope: f32) {
        self.phase_increment = 1.0 / libm::fabsf(self.next_value - self.value) * slope;
        if self.phase_increment > 1.0 {
            self.phase_increment = 1.0;
        }
    }
    pub fn next(&mut self) -> f32 {
        self.phase += self.phase_increment;
        if self.phase > 1.0 {
            self.phase -= 1.0;
            self.value = self.next_value;
            self.direction = !self.direction;
            let rnd = (1.0 - OSCILLATION_MINIMUM_GAP) * Random::get_float() + OSCILLATION_MINIMUM_GAP;
            self.next_value = if self.direction {
                self.value + (1.0 - self.value) * rnd
            } else {
                self.value - (1.0 + self.value) * rnd
            };
        }
        let sin = interpolate(&LUT_RAISED_COS, self.phase, (LUT_RAISED_COS.len() - 1) as f32);
        self.value + (self.next_value - self.value) * sin
    }
}

pub struct Oliverb {
    engine: FxEngine,
    buffer: Vec<u16>,
    input_gain: f32,
    decay: f32,
    diffusion: f32,
    lp: f32,
    hp: f32,
    size: f32,
    smooth_size: f32,
    mod_amount: f32,
    mod_rate: f32,
    pitch_shift_amount: f32,
    lp_decay_1: f32,
    lp_decay_2: f32,
    hp_decay_1: f32,
    hp_decay_2: f32,
    phase: f32,
    ratio: f32,
    level: f32,
    lfo: [RandomOscillator; 9],
}

impl Default for Oliverb {
    fn default() -> Self {
        Self {
            engine: FxEngine::new(16384),
            buffer: vec![0; 16384],
            input_gain: 0.0,
            decay: 0.0,
            diffusion: 0.0,
            lp: 0.0,
            hp: 0.0,
            size: 0.0,
            smooth_size: 0.0,
            mod_amount: 0.0,
            mod_rate: 0.0,
            pitch_shift_amount: 0.0,
            lp_decay_1: 0.0,
            lp_decay_2: 0.0,
            hp_decay_1: 0.0,
            hp_decay_2: 0.0,
            phase: 0.0,
            ratio: 0.0,
            level: 0.0,
            lfo: [RandomOscillator::default(); 9],
        }
    }
}

impl Oliverb {
    /// Like upstream, the filter states, smoothed size and LFO phases survive a re-init.
    pub fn init(&mut self) {
        self.engine.clear(&mut self.buffer);
        self.diffusion = 0.625;
        self.mod_amount = 0.0;
        self.mod_rate = 0.0;
        self.size = 0.5;
        self.input_gain = 1.0;
        self.decay = 0.5;
        self.lp = 1.0;
        self.hp = 0.0;
        self.phase = 0.0;
        self.ratio = 0.0;
        self.pitch_shift_amount = 1.0;
        self.level = 0.0;
        for l in self.lfo.iter_mut() {
            l.init();
        }
    }
    pub fn set_input_gain(&mut self, v: f32) {
        self.input_gain = v;
    }
    pub fn set_decay(&mut self, v: f32) {
        self.decay = v;
    }
    pub fn set_diffusion(&mut self, v: f32) {
        self.diffusion = v;
    }
    pub fn set_lp(&mut self, v: f32) {
        self.lp = v;
    }
    pub fn set_hp(&mut self, v: f32) {
        self.hp = v;
    }
    pub fn set_size(&mut self, v: f32) {
        self.size = v;
    }
    pub fn set_mod_amount(&mut self, v: f32) {
        self.mod_amount = v;
    }
    pub fn set_mod_rate(&mut self, v: f32) {
        self.mod_rate = v;
    }
    pub fn set_ratio(&mut self, v: f32) {
        self.ratio = v;
    }
    pub fn set_pitch_shift_amount(&mut self, v: f32) {
        self.pitch_shift_amount = v;
    }

    pub fn process(&mut self, in_out: &mut [FloatFrame]) {
        let [ap1, ap2, ap3, ap4, dap1a, dap1b, del1, dap2a, dap2b, del2] =
            layout([113, 162, 241, 399, 1253, 1738, 3411, 1513, 1363, 4782]);
        let kap = self.diffusion;
        let mut lp_1 = self.lp_decay_1;
        let mut lp_2 = self.lp_decay_2;
        let mut hp_1 = self.hp_decay_1;
        let mut hp_2 = self.hp_decay_2;
        let mut slope = self.mod_rate * self.mod_rate;
        slope *= slope * slope;
        slope /= 200.0;
        for l in self.lfo.iter_mut() {
            l.set_slope(slope);
        }
        for f in in_out.iter_mut() {
            let mut c = self.engine.start::<Bit16>(&mut self.buffer);
            self.smooth_size += 0.01 * (self.size - self.smooth_size);
            let ps_size = 128.0 + (3410.0 - 128.0) * self.smooth_size;
            self.phase += (1.0 - self.ratio) / ps_size;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            if self.phase <= 0.0 {
                self.phase += 1.0;
            }
            let mut tri = 2.0 * if self.phase >= 0.5 { 1.0 - self.phase } else { self.phase };
            tri = interpolate(&LUT_WINDOW, tri, (LUT_WINDOW.len() - 1) as f32);
            let phase = self.phase * ps_size;
            let mut half = phase + ps_size * 0.5;
            if half >= ps_size {
                half -= ps_size;
            }
            let smooth_size = self.smooth_size;
            let mod_amount = self.mod_amount;
            let lfo = &mut self.lfo;
            let mut interp_lfo = |c: &mut super::fx::Context<'_, Bit16>, d: DelayLine, k: usize, gain: f32| {
                let mut offset = (d.length - 1) as f32 * smooth_size;
                offset += lfo[k].next() * mod_amount;
                let offset = constrain(offset, 1.0, (d.length - 1) as f32);
                c.interpolate_hermite(d, offset, gain);
            };
            let interp = |c: &mut super::fx::Context<'_, Bit16>, d: DelayLine, gain: f32| {
                let offset = (d.length - 1) as f32 * smooth_size;
                let offset = constrain(offset, 1.0, (d.length - 1) as f32);
                c.interpolate_hermite(d, offset, gain);
            };

            c.interpolate_lfo(ap1, 10.0, 0, 60.0, 1.0);
            c.write(ap1, 100, 0.0);
            c.read_value(f.l + f.r, self.input_gain);
            interp_lfo(&mut c, ap1, 1, kap);
            c.write_all_pass(ap1, 0, -kap);
            interp_lfo(&mut c, ap2, 2, kap);
            c.write_all_pass(ap2, 0, -kap);
            interp_lfo(&mut c, ap3, 3, kap);
            c.write_all_pass(ap3, 0, -kap);
            interp_lfo(&mut c, ap4, 4, kap);
            c.write_all_pass(ap4, 0, -kap);
            let mut apout = 0.0;
            c.write_to(&mut apout);

            let decay = self.decay;
            let psa = self.pitch_shift_amount;
            interp_lfo(&mut c, del2, 5, decay * (1.0 - psa));
            c.interpolate_hermite(del2, phase, tri * decay * psa);
            c.interpolate_hermite(del2, half, (1.0 - tri) * decay * psa);
            c.lp(&mut lp_1, self.lp);
            c.hp(&mut hp_1, self.hp);
            c.soft_limit();
            interp_lfo(&mut c, dap1a, 6, -kap);
            c.write_all_pass(dap1a, 0, kap);
            interp(&mut c, dap1b, kap);
            c.write_all_pass(dap1b, 0, -kap);
            c.write(del1, 0, 2.0);
            c.write_value(&mut f.l, 0.0);

            c.load(apout);
            interp_lfo(&mut c, del1, 7, decay * (1.0 - psa));
            c.interpolate_hermite(del1, phase, tri * decay * psa);
            c.interpolate_hermite(del1, half, (1.0 - tri) * decay * psa);
            c.lp(&mut lp_2, self.lp);
            c.hp(&mut hp_2, self.hp);
            c.soft_limit();
            interp_lfo(&mut c, dap2a, 8, kap);
            c.write_all_pass(dap2a, 0, -kap);
            interp(&mut c, dap2b, -kap);
            c.write_all_pass(dap2b, 0, kap);
            c.write(del2, 0, 2.0);
            c.write_value(&mut f.r, 0.0);
        }
        self.lp_decay_1 = lp_1;
        self.lp_decay_2 = lp_2;
        self.hp_decay_1 = hp_1;
        self.hp_decay_2 = hp_2;
    }
}
