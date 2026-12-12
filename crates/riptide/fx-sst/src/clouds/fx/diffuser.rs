// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/fx/diffuser.h` (Copyright 2014 Emilie Gillet, MIT licence; see
//! NOTICE.md).
use super::fx_engine::{delay_lines, Context, DelayLine, FxEngine, FORMAT_32_BIT};
use crate::clouds::mem::{Mem, Ptr};
use crate::clouds::parameters::FloatFrame;

type E = FxEngine<2048, FORMAT_32_BIT>;
const LINES: [DelayLine; 8] = delay_lines([126, 180, 269, 444, 151, 205, 245, 405]);

#[derive(Default)]
pub struct Diffuser {
    engine: E,
    amount: f32,
}

impl Diffuser {
    pub fn init(&mut self, mem: &mut Mem, buffer: Ptr) {
        self.engine.init(mem, buffer);
    }

    pub fn set_amount(&mut self, amount: f32) {
        self.amount = amount;
    }

    pub fn process(&mut self, mem: &mut Mem, in_out: &mut [FloatFrame]) {
        let [apl1, apl2, apl3, apl4, apr1, apr2, apr3, apr4] = LINES;
        let mut c = Context::<2048, FORMAT_32_BIT>::default();
        let kap = 0.625f32;
        for f in in_out.iter_mut() {
            self.engine.start(&mut c);
            let mut wet = 0.0f32;
            c.read_value1(f[0]);
            for ap in [apl1, apl2, apl3, apl4] {
                c.read(mem, ap, -1, kap);
                c.write_all_pass(mem, ap, 0, -kap);
            }
            c.write_value_scale(&mut wet, 0.0);
            f[0] += self.amount * (wet - f[0]);

            c.read_value1(f[1]);
            for ap in [apr1, apr2, apr3, apr4] {
                c.read(mem, ap, -1, kap);
                c.write_all_pass(mem, ap, 0, -kap);
            }
            c.write_value_scale(&mut wet, 0.0);
            f[1] += self.amount * (wet - f[1]);
        }
    }
}
