// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/shared/SmoothedValue.h` (Surge XT, GPL-3.0-or-later), itself taken from the
//! JUCE library: Copyright (c) 2020 Raw Material Software Limited, ISC licence (see NOTICE.md).
//!
//! `SmoothedValue<float, Linear>` is [`SmoothedLinear`]; `SmoothedValue<float, Multiplicative>`
//! is [`SmoothedMult`]. Multiplicative smoothing can never reach a target of zero.
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Clone, Copy, Debug)]
pub struct SmoothedValue<const MULT: bool> {
    current_value: f32,
    target: f32,
    countdown: i32,
    step: f32,
    steps_to_target: i32,
}

pub type SmoothedLinear = SmoothedValue<false>;
pub type SmoothedMult = SmoothedValue<true>;

impl<const MULT: bool> Default for SmoothedValue<MULT> {
    fn default() -> Self {
        Self::new(if MULT { 1.0 } else { 0.0 })
    }
}

impl<const MULT: bool> SmoothedValue<MULT> {
    pub const fn new(initial: f32) -> Self {
        SmoothedValue {
            current_value: initial,
            target: initial,
            countdown: 0,
            step: 0.0,
            steps_to_target: 0,
        }
    }
    #[inline]
    pub fn is_smoothing(&self) -> bool {
        self.countdown > 0
    }
    #[inline]
    pub fn get_current_value(&self) -> f32 {
        self.current_value
    }
    #[inline]
    pub fn get_target_value(&self) -> f32 {
        self.target
    }
    pub fn set_current_and_target_value(&mut self, v: f32) {
        self.target = v;
        self.current_value = v;
        self.countdown = 0;
    }
    /// `reset(sampleRate, rampLengthInSeconds)`.
    pub fn reset_sr(&mut self, sample_rate: f64, ramp_seconds: f64) {
        self.reset((ramp_seconds * sample_rate).floor() as i32);
    }
    /// `reset(numSteps)`.
    pub fn reset(&mut self, num_steps: i32) {
        self.steps_to_target = num_steps;
        let t = self.target;
        self.set_current_and_target_value(t);
    }
    pub fn set_target_value(&mut self, v: f32) {
        if v == self.target {
            return;
        }
        if self.steps_to_target <= 0 {
            self.set_current_and_target_value(v);
            return;
        }
        self.target = v;
        self.countdown = self.steps_to_target;
        self.set_step_size();
    }
    #[inline]
    pub fn get_next_value(&mut self) -> f32 {
        if !self.is_smoothing() {
            return self.target;
        }
        self.countdown -= 1;
        if self.is_smoothing() {
            self.set_next_value();
        } else {
            self.current_value = self.target;
        }
        self.current_value
    }
    pub fn skip(&mut self, num_samples: i32) -> f32 {
        if num_samples >= self.countdown {
            let t = self.target;
            self.set_current_and_target_value(t);
            return t;
        }
        if MULT {
            // std::pow(float, int) promotes to double
            self.current_value *= (self.step as f64).powf(num_samples as f64) as f32;
        } else {
            self.current_value += self.step * num_samples as f32;
        }
        self.countdown -= num_samples;
        self.current_value
    }
    #[inline]
    fn set_step_size(&mut self) {
        if MULT {
            self.step = ((self.target.abs().ln() - self.current_value.abs().ln())
                / self.countdown as f32)
                .exp();
        } else {
            self.step = (self.target - self.current_value) / self.countdown as f32;
        }
    }
    #[inline]
    fn set_next_value(&mut self) {
        if MULT {
            self.current_value *= self.step;
        } else {
            self.current_value += self.step;
        }
    }
}
