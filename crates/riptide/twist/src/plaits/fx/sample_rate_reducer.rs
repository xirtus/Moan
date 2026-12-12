// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/fx/sample_rate_reducer.h` (Copyright 2016 Emilie Gillet, MIT licence).
//! Sample rate reducer. (Not used by the bank-1 engines; kept for completeness.)
#![allow(dead_code)]
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct SampleRateReducer {
    phase: f32,
    sample: f32,
    previous_sample: f32,
    next_sample: f32,
}

impl SampleRateReducer {
    pub fn init(&mut self) {
        *self = SampleRateReducer::default();
    }

    /// `Process<optimized_handling_of_special_cases>(frequency, in_out, size)`.
    pub fn process(
        &mut self,
        optimized_handling_of_special_cases: bool,
        frequency: f32,
        in_out: &mut [f32],
    ) {
        let mut frequency = frequency;
        if optimized_handling_of_special_cases {
            // Use fast specialized implementations for target rates close to the
            // original rates. Caveats:
            // - The size argument must be a multiple of 4.
            // - There will be a transition glitch between the "optimized" and the
            //   "common case" code, so don't use this when frequency is modulated!
            // - The optimized code is not a truly variable reclocking, instead,
            //   this is a crossfade between reclocking at SR / 2N and SR / N.
            if frequency >= 1.0 {
                return;
            } else if frequency >= 0.5 {
                self.process_half(2.0 - 2.0 * frequency, in_out);
                return;
            } else if frequency >= 0.25 {
                self.process_quarter(2.0 - 4.0 * frequency, in_out);
                return;
            }
        } else {
            frequency = constrain(frequency, 0.0, 1.0);
        }
        let mut previous_sample = self.previous_sample;
        let mut next_sample = self.next_sample;
        let mut sample = self.sample;
        let mut phase = self.phase;
        for x in in_out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            phase += frequency;
            if phase >= 1.0 {
                phase -= 1.0;
                let t = phase / frequency;
                // t = 0: the transition occurred right at this sample.
                // t = 1: the transition occurred at the previous sample.
                // Use linear interpolation to recover the fractional sample.
                let new_sample = previous_sample + (*x - previous_sample) * (1.0 - t);
                let discontinuity = new_sample - sample;
                this_sample += discontinuity * this_blep_sample(t);
                next_sample += discontinuity * next_blep_sample(t);
                sample = new_sample;
            }
            next_sample += sample;
            previous_sample = *x;
            *x = this_sample;
        }
        self.phase = phase;
        self.next_sample = next_sample;
        self.sample = sample;
        self.previous_sample = previous_sample;
    }

    fn process_half(&mut self, amount: f32, in_out: &mut [f32]) {
        for c in in_out.chunks_exact_mut(2) {
            c[1] += (c[0] - c[1]) * amount;
        }
        let last = in_out[in_out.len() - 1];
        self.sample = last;
        self.next_sample = last;
        self.previous_sample = last;
    }

    fn process_quarter(&mut self, amount: f32, in_out: &mut [f32]) {
        for c in in_out.chunks_exact_mut(4) {
            c[1] = c[0];
            c[2] += (c[0] - c[2]) * amount;
            c[3] = c[2];
        }
        let last = in_out[in_out.len() - 1];
        self.sample = last;
        self.next_sample = last;
        self.previous_sample = last;
    }
}
