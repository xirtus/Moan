// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/fx/pitch_shifter.h` (Copyright 2014 Emilie Gillet, MIT licence; see
//! NOTICE.md). Its 8 KB of delay memory starts at the correlator's bit buffers (Clouds shares
//! them, as the two are never used in the same mode).
use super::fx_engine::{delay_lines, Context, DelayLine, FxEngine, FORMAT_16_BIT};
use crate::clouds::mem::{Mem, Ptr};
use crate::clouds::parameters::FloatFrame;
use crate::clouds::stmlib::one_pole;

type E = FxEngine<4096, FORMAT_16_BIT>;
const LINES: [DelayLine; 2] = delay_lines([2047, 2047]);

#[derive(Default)]
pub struct PitchShifter {
    engine: E,
    phase: f32,
    ratio: f32,
    size: f32,
}

impl PitchShifter {
    pub fn init(&mut self, mem: &mut Mem, buffer: Ptr) {
        self.engine.init(mem, buffer);
        self.phase = 0.0;
        self.size = 2047.0;
    }

    pub fn clear(&mut self, mem: &mut Mem) {
        self.engine.clear(mem);
    }

    pub fn process(&mut self, mem: &mut Mem, in_out: &mut [FloatFrame]) {
        for f in in_out.iter_mut() {
            self.process_one(mem, f);
        }
    }

    fn process_one(&mut self, mem: &mut Mem, io: &mut FloatFrame) {
        let [left, right] = LINES;
        let mut c = Context::<4096, FORMAT_16_BIT>::default();
        self.engine.start(&mut c);

        self.phase += (1.0 - self.ratio) / self.size;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        if self.phase <= 0.0 {
            self.phase += 1.0;
        }
        let tri = 2.0
            * (if self.phase >= 0.5 {
                1.0 - self.phase
            } else {
                self.phase
            });
        let phase = self.phase * self.size;
        let mut half = phase + self.size * 0.5;
        if half >= self.size {
            half -= self.size;
        }

        c.read_value(io[0], 1.0);
        c.write(mem, left, 0, 0.0);
        c.interpolate(mem, left, phase, tri);
        c.interpolate(mem, left, half, 1.0 - tri);
        c.write_value_scale(&mut io[0], 0.0);

        c.read_value(io[1], 1.0);
        c.write(mem, right, 0, 0.0);
        c.interpolate(mem, right, phase, tri);
        c.interpolate(mem, right, half, 1.0 - tri);
        c.write_value_scale(&mut io[1], 0.0);
    }

    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = ratio;
    }

    pub fn set_size(&mut self, size: f32) {
        let target_size = 128.0 + (2047.0 - 128.0) * size * size * size;
        one_pole(&mut self.size, target_size, 0.05);
    }
}
