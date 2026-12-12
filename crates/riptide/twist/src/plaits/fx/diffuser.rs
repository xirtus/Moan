// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/fx/diffuser.h` (Copyright 2016 Emilie Gillet, MIT licence).
//! Granular diffuser.
use super::fx_engine::{reserve, DelayLine, FxEngine, LfoIndex};

const MEMORY: [DelayLine; 7] = reserve([126, 180, 269, 444, 1653, 2010, 3411]);
const _: () = assert!(
    MEMORY[6].base + MEMORY[6].length <= 8192,
    "delay_memory_full"
);

pub const DIFFUSER_BUFFER_SIZE: usize = 8192;

#[derive(Clone, Copy, Default)]
pub struct Diffuser {
    engine: FxEngine<8192>,
    lp_decay: f32,
}

impl Diffuser {
    pub fn init(&mut self) {
        self.engine.init();
        self.engine.set_lfo_frequency(LfoIndex::Lfo1, 0.3 / 48000.0);
        self.lp_decay = 0.0;
    }

    pub fn clear(&mut self, buffer: &mut [u16]) {
        self.engine.clear(buffer);
    }

    pub fn process(&mut self, amount: f32, rt: f32, in_out: &mut [f32], buffer: &mut [u16]) {
        let [ap1, ap2, ap3, ap4, dapa, dapb, del] = MEMORY;
        const TAIL: i32 = -1;
        let kap = 0.625f32;
        let klp = 0.75f32;
        let mut lp = self.lp_decay;
        for s in in_out.iter_mut() {
            let mut c = self.engine.start(buffer);
            c.read_input(*s);
            c.read(ap1, TAIL, kap);
            c.write_all_pass(ap1, 0, -kap);
            c.read(ap2, TAIL, kap);
            c.write_all_pass(ap2, 0, -kap);
            c.read(ap3, TAIL, kap);
            c.write_all_pass(ap3, 0, -kap);
            c.interpolate_lfo(ap4, 400.0, LfoIndex::Lfo1, 43.0, kap);
            c.write_all_pass(ap4, 0, -kap);
            c.interpolate_lfo(del, 3070.0, LfoIndex::Lfo1, 340.0, rt);
            c.lp(&mut lp, klp);
            c.read(dapa, TAIL, -kap);
            c.write_all_pass(dapa, 0, kap);
            c.read(dapb, TAIL, kap);
            c.write_all_pass(dapb, 0, -kap);
            c.write(del, 0, 2.0);
            let wet = c.write_value_scaled(0.0);
            *s += amount * (wet - *s);
        }
        self.lp_decay = lp;
    }
}
