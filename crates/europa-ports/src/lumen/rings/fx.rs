// SPDX-License-Identifier: MIT
//! Rings reverb, chorus and ensemble (Copyright 2015 Emilie Gillet, MIT).
//! All three share one 32768-word delay memory, as on the module.

use crate::lumen::clouds::fx::{layout, Bit16, FxEngine, TAIL};
use crate::lumen::stmlib::interpolate;

use super::resources::LUT_SINE;

pub struct Reverb {
    engine: FxEngine,
    amount: f32,
    input_gain: f32,
    reverb_time: f32,
    diffusion: f32,
    lp: f32,
    lp_decay_1: f32,
    lp_decay_2: f32,
}

impl Default for Reverb {
    fn default() -> Self {
        Self {
            engine: FxEngine::new(32768),
            amount: 0.0,
            input_gain: 0.0,
            reverb_time: 0.0,
            diffusion: 0.0,
            lp: 0.0,
            lp_decay_1: 0.0,
            lp_decay_2: 0.0,
        }
    }
}

impl Reverb {
    pub fn init(&mut self, buffer: &mut [u16]) {
        self.engine.clear(buffer);
        self.engine.set_lfo_frequency(0, 0.5 / 48000.0);
        self.engine.set_lfo_frequency(1, 0.3 / 48000.0);
        self.lp = 0.7;
        self.diffusion = 0.625;
    }
    pub fn clear(&mut self, buffer: &mut [u16]) {
        self.engine.clear(buffer);
    }
    pub fn set_amount(&mut self, v: f32) {
        self.amount = v;
    }
    pub fn set_input_gain(&mut self, v: f32) {
        self.input_gain = v;
    }
    pub fn set_time(&mut self, v: f32) {
        self.reverb_time = v;
    }
    pub fn set_diffusion(&mut self, v: f32) {
        self.diffusion = v;
    }
    pub fn set_lp(&mut self, v: f32) {
        self.lp = v;
    }
    pub fn process(&mut self, buffer: &mut [u16], left: &mut [f32], right: &mut [f32]) {
        let [ap1, ap2, ap3, ap4, dap1a, dap1b, del1, dap2a, dap2b, del2] =
            layout([150, 214, 319, 527, 2182, 2690, 4501, 2525, 2197, 6312]);
        let kap = self.diffusion;
        let klp = self.lp;
        let krt = self.reverb_time;
        let amount = self.amount;
        let gain = self.input_gain;
        let mut lp_1 = self.lp_decay_1;
        let mut lp_2 = self.lp_decay_2;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let mut wet = 0.0;
            let mut apout = 0.0;
            let mut c = self.engine.start::<Bit16>(buffer);
            c.read_value(*l + *r, gain);
            c.read(ap1, TAIL, kap);
            c.write_all_pass(ap1, 0, -kap);
            c.read(ap2, TAIL, kap);
            c.write_all_pass(ap2, 0, -kap);
            c.read(ap3, TAIL, kap);
            c.write_all_pass(ap3, 0, -kap);
            c.read(ap4, TAIL, kap);
            c.write_all_pass(ap4, 0, -kap);
            c.write_to(&mut apout);
            c.load(apout);
            c.interpolate_lfo(del2, 6261.0, 1, 50.0, krt);
            c.lp(&mut lp_1, klp);
            c.read(dap1a, TAIL, -kap);
            c.write_all_pass(dap1a, 0, kap);
            c.read(dap1b, TAIL, kap);
            c.write_all_pass(dap1b, 0, -kap);
            c.write(del1, 0, 2.0);
            c.write_value(&mut wet, 0.0);
            *l += (wet - *l) * amount;
            c.load(apout);
            c.interpolate_lfo(del1, 4460.0, 0, 40.0, krt);
            c.lp(&mut lp_2, klp);
            c.read(dap2a, TAIL, kap);
            c.write_all_pass(dap2a, 0, -kap);
            c.read(dap2b, TAIL, -kap);
            c.write_all_pass(dap2b, 0, kap);
            c.write(del2, 0, 2.0);
            c.write_value(&mut wet, 0.0);
            *r += (wet - *r) * amount;
        }
        self.lp_decay_1 = lp_1;
        self.lp_decay_2 = lp_2;
    }
}

pub struct Chorus {
    engine: FxEngine,
    amount: f32,
    depth: f32,
    phase_1: f32,
    phase_2: f32,
}

impl Default for Chorus {
    fn default() -> Self {
        Self { engine: FxEngine::new(2048), amount: 0.0, depth: 0.0, phase_1: 0.0, phase_2: 0.0 }
    }
}

impl Chorus {
    pub fn init(&mut self, buffer: &mut [u16]) {
        self.engine.clear(buffer);
        self.phase_1 = 0.0;
        self.phase_2 = 0.0;
    }
    pub fn set_amount(&mut self, v: f32) {
        self.amount = v;
    }
    pub fn set_depth(&mut self, v: f32) {
        self.depth = v * 384.0;
    }
    pub fn process(&mut self, buffer: &mut [u16], left: &mut [f32], right: &mut [f32]) {
        let [line] = layout([2047]);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let mut c = self.engine.start::<Bit16>(buffer);
            let dry_amount = 1.0 - self.amount * 0.5;
            self.phase_1 += 4.17e-06;
            if self.phase_1 >= 1.0 {
                self.phase_1 -= 1.0;
            }
            self.phase_2 += 5.417e-06;
            if self.phase_2 >= 1.0 {
                self.phase_2 -= 1.0;
            }
            let sin_1 = interpolate(&LUT_SINE, self.phase_1, 4096.0);
            let cos_1 = interpolate(&LUT_SINE, self.phase_1 + 0.25, 4096.0);
            let sin_2 = interpolate(&LUT_SINE, self.phase_2, 4096.0);
            let cos_2 = interpolate(&LUT_SINE, self.phase_2 + 0.25, 4096.0);
            let mut wet = 0.0;
            c.read_value(*l, 0.5);
            c.read_value(*r, 0.5);
            c.write(line, 0, 0.0);
            c.interpolate(line, sin_1 * self.depth + 1200.0, 0.5);
            c.interpolate(line, sin_2 * self.depth + 800.0, 0.5);
            c.write_value(&mut wet, 0.0);
            *l = wet * self.amount + *l * dry_amount;
            c.interpolate(line, cos_1 * self.depth + 800.0 + cos_2 * 0.0, 0.5);
            c.interpolate(line, cos_2 * self.depth + 1200.0, 0.5);
            c.write_value(&mut wet, 0.0);
            *r = wet * self.amount + *r * dry_amount;
        }
    }
}

pub struct Ensemble {
    engine: FxEngine,
    amount: f32,
    depth: f32,
    phase_1: f32,
    phase_2: f32,
}

impl Default for Ensemble {
    fn default() -> Self {
        Self { engine: FxEngine::new(4096), amount: 0.0, depth: 0.0, phase_1: 0.0, phase_2: 0.0 }
    }
}

impl Ensemble {
    pub fn init(&mut self, buffer: &mut [u16]) {
        self.engine.clear(buffer);
        self.phase_1 = 0.0;
        self.phase_2 = 0.0;
    }
    pub fn set_amount(&mut self, v: f32) {
        self.amount = v;
    }
    pub fn set_depth(&mut self, v: f32) {
        self.depth = v * 128.0;
    }
    pub fn process(&mut self, buffer: &mut [u16], left: &mut [f32], right: &mut [f32]) {
        let [line_l, line_r] = layout([2047, 2047]);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let mut c = self.engine.start::<Bit16>(buffer);
            let dry_amount = 1.0 - self.amount * 0.5;
            self.phase_1 += 1.57e-05;
            if self.phase_1 >= 1.0 {
                self.phase_1 -= 1.0;
            }
            self.phase_2 += 1.37e-04;
            if self.phase_2 >= 1.0 {
                self.phase_2 -= 1.0;
            }
            let phi_1 = (self.phase_1 * 4096.0) as i32;
            let slow_0 = LUT_SINE[(phi_1 & 4095) as usize];
            let slow_120 = LUT_SINE[((phi_1 + 1365) & 4095) as usize];
            let slow_240 = LUT_SINE[((phi_1 + 2730) & 4095) as usize];
            let phi_2 = (self.phase_2 * 4096.0) as i32;
            let fast_0 = LUT_SINE[(phi_2 & 4095) as usize];
            let fast_120 = LUT_SINE[((phi_2 + 1365) & 4095) as usize];
            let fast_240 = LUT_SINE[((phi_2 + 2730) & 4095) as usize];
            let a = self.depth * 1.0;
            let b = self.depth * 0.1;
            let mod_1 = slow_0 * a + fast_0 * b;
            let mod_2 = slow_120 * a + fast_120 * b;
            let mod_3 = slow_240 * a + fast_240 * b;
            let mut wet = 0.0;
            c.read_value(*l, 1.0);
            c.write(line_l, 0, 0.0);
            c.read_value(*r, 1.0);
            c.write(line_r, 0, 0.0);
            c.interpolate(line_l, mod_1 + 1024.0, 0.33);
            c.interpolate(line_l, mod_2 + 1024.0, 0.33);
            c.interpolate(line_r, mod_3 + 1024.0, 0.33);
            c.write_value(&mut wet, 0.0);
            *l = wet * self.amount + *l * dry_amount;
            c.interpolate(line_r, mod_1 + 1024.0, 0.33);
            c.interpolate(line_r, mod_2 + 1024.0, 0.33);
            c.interpolate(line_l, mod_3 + 1024.0, 0.33);
            c.write_value(&mut wet, 0.0);
            *r = wet * self.amount + *r * dry_amount;
        }
    }
}
