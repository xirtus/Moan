// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/harmonic_oscillator.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Harmonic oscillator based on Chebyshev polynomials.
//! Works well for a small number of harmonics. For the higher order harmonics,
//! we need to reinitialize the recurrence by computing two high harmonics.
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy)]
pub struct HarmonicOscillator<const N: usize> {
    phase: f32,
    frequency: f32,
    amplitude: [f32; N],
}

impl<const N: usize> Default for HarmonicOscillator<N> {
    fn default() -> Self {
        HarmonicOscillator {
            phase: 0.0,
            frequency: 0.0,
            amplitude: [0.0; N],
        }
    }
}

impl<const N: usize> HarmonicOscillator<N> {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.frequency = 0.0;
        self.amplitude = [0.0; N];
    }

    /// `Render<first_harmonic_index>(frequency, amplitudes, out, size)`.
    pub fn render(
        &mut self,
        first_harmonic_index: i32,
        frequency: f32,
        amplitudes: &[f32],
        out: &mut [f32],
    ) {
        let size = out.len();
        let frequency = if frequency >= 0.5 { 0.5 } else { frequency };

        let mut am = [ParameterInterpolator::default(); N];
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);

        for i in 0..N {
            let mut f = frequency * (first_harmonic_index + i as i32) as f32;
            if f >= 0.5 {
                f = 0.5;
            }
            am[i] = ParameterInterpolator::new(
                self.amplitude[i],
                amplitudes[i] * (1.0 - f * 2.0),
                size,
            );
        }

        for o in out.iter_mut() {
            self.phase += fm.next();
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let two_x = 2.0 * interpolate(&LUT_SINE, self.phase, 1024.0);
            let (mut previous, mut current);
            if first_harmonic_index == 1 {
                previous = 1.0f32;
                current = two_x * 0.5;
            } else {
                let k = first_harmonic_index as f32;
                previous = interpolate_wrap(&LUT_SINE, self.phase * (k - 1.0) + 0.25, 1024.0);
                current = interpolate_wrap(&LUT_SINE, self.phase * k, 1024.0);
            }

            let mut sum = 0.0f32;
            for a in am.iter_mut() {
                sum += a.next() * current;
                let temp = current;
                current = two_x * current - previous;
                previous = temp;
            }
            if first_harmonic_index == 1 {
                *o = sum;
            } else {
                *o += sum;
            }
        }
        self.frequency = fm.value;
        for i in 0..N {
            self.amplitude[i] = am[i].value;
        }
    }
}
