// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/sample_rate_converter.h` (Copyright 2014 Emilie Gillet, MIT licence;
//! see NOTICE.md), for the two instances Clouds uses: `<-2, 45, src_filter_1x_2_45>` (down)
//! and `<+2, 45, src_filter_1x_2_45>` (up).
use super::parameters::FloatFrame;
use super::resources::SRC_FILTER_1X_2_45;

const FILTER_SIZE: usize = 45;

pub struct SampleRateConverter<const RATIO: i32> {
    coefficients: [f32; FILTER_SIZE],
    history: [FloatFrame; FILTER_SIZE * 2],
    history_ptr: i32,
}

impl<const RATIO: i32> Default for SampleRateConverter<RATIO> {
    fn default() -> Self {
        SampleRateConverter {
            coefficients: [0.0; FILTER_SIZE],
            history: [[0.0; 2]; FILTER_SIZE * 2],
            history_ptr: 0,
        }
    }
}

impl<const RATIO: i32> SampleRateConverter<RATIO> {
    pub fn init(&mut self) {
        self.history = [[0.0; 2]; FILTER_SIZE * 2];
        self.coefficients
            .copy_from_slice(&SRC_FILTER_1X_2_45[..FILTER_SIZE]);
        self.history_ptr = FILTER_SIZE as i32 - 1;
    }

    /// `Process(in, out, input_size)`; returns the number of frames written.
    pub fn process(&mut self, input: &[FloatFrame], out: &mut [FloatFrame]) -> usize {
        let mut history_ptr = self.history_ptr;
        let scale = if RATIO < 0 { 1.0f32 } else { RATIO as f32 };
        let mut input_size = input.len();
        let mut ip = 0;
        let mut op = 0;
        while input_size != 0 {
            let consumed = if RATIO < 0 { -RATIO } else { 1 };
            for _ in 0..consumed {
                let x = input[ip];
                ip += 1;
                self.history[(history_ptr + FILTER_SIZE as i32) as usize] = x;
                self.history[history_ptr as usize] = x;
                input_size -= 1;
                history_ptr -= 1;
                if history_ptr < 0 {
                    history_ptr += FILTER_SIZE as i32;
                }
            }
            let produced = if RATIO > 0 { RATIO } else { 1 };
            for i in 0..produced {
                let mut y_l = 0.0f32;
                let mut y_r = 0.0f32;
                let mut x = (history_ptr + 1) as usize;
                let mut j = i as usize;
                while j < FILTER_SIZE {
                    let h = self.coefficients[j];
                    y_l += self.history[x][0] * h;
                    y_r += self.history[x][1] * h;
                    x += 1;
                    j += produced as usize;
                }
                out[op] = [y_l * scale, y_r * scale];
                op += 1;
            }
        }
        self.history_ptr = history_ptr;
        op
    }
}
