// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/fx/low_pass_gate.h` (Copyright 2016 Emilie Gillet, MIT licence).
//! Approximative low pass gate.
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct LowPassGate {
    previous_gain: f32,
    filter: Svf,
}

impl LowPassGate {
    pub fn init(&mut self) {
        self.previous_gain = 0.0;
        self.filter.init();
    }

    pub fn process_in_place(
        &mut self,
        gain: f32,
        frequency: f32,
        hf_bleed: f32,
        in_out: &mut [f32],
    ) {
        let mut gain_modulation =
            ParameterInterpolator::new(self.previous_gain, gain, in_out.len());
        self.filter
            .set_f_q(FrequencyApproximation::Dirty, frequency, 0.4);
        for x in in_out.iter_mut() {
            let s = *x * gain_modulation.next();
            let lp = self.filter.process(FilterMode::LowPass, s);
            *x = lp + (s - lp) * hf_bleed;
        }
        self.previous_gain = gain_modulation.value;
    }

    /// The `(in, short* out, size, stride)` variant; `out` gets one sample per input.
    pub fn process(
        &mut self,
        gain: f32,
        frequency: f32,
        hf_bleed: f32,
        input: &[f32],
        out: &mut [i16],
    ) {
        let mut gain_modulation = ParameterInterpolator::new(self.previous_gain, gain, input.len());
        self.filter
            .set_f_q(FrequencyApproximation::Dirty, frequency, 0.4);
        for (o, &x) in out.iter_mut().zip(input.iter()) {
            let s = x * gain_modulation.next();
            let lp = self.filter.process(FilterMode::LowPass, s);
            *o = clip16(((lp + (s - lp) * hf_bleed) as i32).saturating_add(1)) as i16;
        }
        self.previous_gain = gain_modulation.value;
    }
}
