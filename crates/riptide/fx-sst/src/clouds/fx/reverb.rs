// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/fx/reverb.h` (Copyright 2014 Emilie Gillet, MIT licence; see NOTICE.md).
//! Griesinger topology from the Dattorro paper: 4 input allpasses, then a loop of 2 x (2 AP +
//! 1 delay), with LFO smearing in the first AP and on the long delays.
use super::fx_engine::{delay_lines, Context, DelayLine, FxEngine, FORMAT_12_BIT};
use crate::clouds::mem::{Mem, Ptr};
use crate::clouds::parameters::FloatFrame;

type E = FxEngine<16384, FORMAT_12_BIT>;
const LINES: [DelayLine; 10] =
    delay_lines([113, 162, 241, 399, 1653, 2038, 3411, 1913, 1663, 4782]);

#[derive(Default)]
pub struct Reverb {
    engine: E,
    amount: f32,
    input_gain: f32,
    reverb_time: f32,
    diffusion: f32,
    lp: f32,
    lp_decay_1: f32,
    lp_decay_2: f32,
}

impl Reverb {
    pub fn init(&mut self, mem: &mut Mem, buffer: Ptr) {
        self.engine.init(mem, buffer);
        self.engine.set_lfo_frequency(0, 0.5 / 32000.0);
        self.engine.set_lfo_frequency(1, 0.3 / 32000.0);
        self.lp = 0.7;
        self.diffusion = 0.625;
    }

    pub fn process(&mut self, mem: &mut Mem, in_out: &mut [FloatFrame]) {
        let [ap1, ap2, ap3, ap4, dap1a, dap1b, del1, dap2a, dap2b, del2] = LINES;
        let mut c = Context::<16384, FORMAT_12_BIT>::default();
        let kap = self.diffusion;
        let klp = self.lp;
        let krt = self.reverb_time;
        let amount = self.amount;
        let gain = self.input_gain;
        let mut lp_1 = self.lp_decay_1;
        let mut lp_2 = self.lp_decay_2;

        for f in in_out.iter_mut() {
            let mut wet = 0.0f32;
            let mut apout = 0.0f32;
            self.engine.start(&mut c);

            // Smear AP1 inside the loop.
            c.interpolate_lfo(mem, ap1, 10.0, 0, 60.0, 1.0);
            c.write(mem, ap1, 100, 0.0);

            c.read_value(f[0] + f[1], gain);

            // Diffuse through 4 allpasses.
            for ap in [ap1, ap2, ap3, ap4] {
                c.read(mem, ap, -1, kap);
                c.write_all_pass(mem, ap, 0, -kap);
            }
            c.write_value(&mut apout);

            // Main reverb loop.
            c.load(apout);
            c.interpolate_lfo(mem, del2, 4680.0, 1, 100.0, krt);
            c.lp(&mut lp_1, klp);
            c.read(mem, dap1a, -1, -kap);
            c.write_all_pass(mem, dap1a, 0, kap);
            c.read(mem, dap1b, -1, kap);
            c.write_all_pass(mem, dap1b, 0, -kap);
            c.write(mem, del1, 0, 2.0);
            c.write_value_scale(&mut wet, 0.0);

            f[0] += (wet - f[0]) * amount;

            c.load(apout);
            c.read(mem, del1, -1, krt);
            c.lp(&mut lp_2, klp);
            c.read(mem, dap2a, -1, kap);
            c.write_all_pass(mem, dap2a, 0, -kap);
            c.read(mem, dap2b, -1, -kap);
            c.write_all_pass(mem, dap2b, 0, kap);
            c.write(mem, del2, 0, 2.0);
            c.write_value_scale(&mut wet, 0.0);

            f[1] += (wet - f[1]) * amount;
        }

        self.lp_decay_1 = lp_1;
        self.lp_decay_2 = lp_2;
    }

    pub fn set_amount(&mut self, amount: f32) {
        self.amount = amount;
    }
    pub fn set_input_gain(&mut self, input_gain: f32) {
        self.input_gain = input_gain;
    }
    pub fn set_time(&mut self, reverb_time: f32) {
        self.reverb_time = reverb_time;
    }
    pub fn set_diffusion(&mut self, diffusion: f32) {
        self.diffusion = diffusion;
    }
    pub fn set_lp(&mut self, lp: f32) {
        self.lp = lp;
    }
}
