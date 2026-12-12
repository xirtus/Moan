// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/spring_reverb/SchroederAllpass.h` (Surge XT, GPL-3.0-or-later; Jatin
//! Chowdhury): nested Schroeder allpass (`SchroederAllpass<F32x4, 2>` in the spring reverb),
//! each stage a Thiran-interpolated delay line.
//!
//! Memory note: upstream gives every stage a `1 << 18`-sample `F32x4` delay line (8 MiB each,
//! 268 MiB for the reverb's 32 lines) although the longest delay ever set is 3.35 ms. The
//! output does not depend on the buffer size as long as the delay fits, so we use
//! [`APF_MAX_DELAY`] samples (enough for sample rates up to ~1.2 MHz).
use crate::shared::delay_line::{DelayLine, DlSample, InterpThiran};

/// Maximum allpass delay in samples (upstream: `1 << 18`; see module docs).
pub const APF_MAX_DELAY: i32 = 1 << 12;

/// First-order Schroeder allpass (`SchroederAllpass<T, 1>`).
pub struct SchroederAllpass1<T: DlSample> {
    delay: DelayLine<T, InterpThiran>,
    g: T,
}

impl<T: DlSample> Default for SchroederAllpass1<T> {
    fn default() -> Self {
        SchroederAllpass1 {
            delay: DelayLine::new(APF_MAX_DELAY),
            g: T::default(),
        }
    }
}

impl<T: DlSample> SchroederAllpass1<T> {
    pub fn prepare(&mut self, _sample_rate: f32) {
        self.delay.prepare(1);
    }
    pub fn reset(&mut self) {
        self.delay.reset();
    }
    pub fn set_params(&mut self, delay_samp: f32, feedback: T) {
        self.delay.set_delay(delay_samp);
        self.g = feedback;
    }
    #[inline]
    pub fn process_sample(&mut self, x: T) -> T {
        let delay_out = self.delay.pop_sample(0);
        let x = x + self.g * delay_out;
        self.delay.push_sample(0, x);
        delay_out - self.g * x
    }
}

/// Second-order nested Schroeder allpass (`SchroederAllpass<T, 2>`).
pub struct SchroederAllpass2<T: DlSample> {
    delay: DelayLine<T, InterpThiran>,
    nested_allpass: SchroederAllpass1<T>,
    g: T,
}

impl<T: DlSample> Default for SchroederAllpass2<T> {
    fn default() -> Self {
        SchroederAllpass2 {
            delay: DelayLine::new(APF_MAX_DELAY),
            nested_allpass: SchroederAllpass1::default(),
            g: T::default(),
        }
    }
}

impl<T: DlSample> SchroederAllpass2<T> {
    pub fn prepare(&mut self, sample_rate: f32) {
        self.delay.prepare(1);
        self.nested_allpass.prepare(sample_rate);
    }
    pub fn reset(&mut self) {
        self.delay.reset();
        self.nested_allpass.reset();
    }
    pub fn set_params(&mut self, delay_samp: f32, feedback: T) {
        self.delay.set_delay(delay_samp);
        self.g = feedback;
        self.nested_allpass.set_params(delay_samp, feedback);
    }
    #[inline]
    pub fn process_sample(&mut self, x: T) -> T {
        let p = self.delay.pop_sample(0);
        let delay_out = self.nested_allpass.process_sample(p);
        let x = x + self.g * delay_out;
        self.delay.push_sample(0, x);
        delay_out - self.g * x
    }
}
