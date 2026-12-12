// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/wavetable_oscillator.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Integrated wavetable synthesis.
use super::oscillator::K_MAX_FREQUENCY;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct Differentiator {
    lp: f32,
    previous: f32,
}

impl Differentiator {
    pub fn init(&mut self) {
        self.previous = 0.0;
        self.lp = 0.0;
    }
    #[inline]
    pub fn process(&mut self, coefficient: f32, s: f32) -> f32 {
        one_pole(&mut self.lp, s - self.previous, coefficient);
        self.previous = s;
        self.lp
    }
}

#[inline(always)]
pub fn interpolate_wave(table: &[i16], index_integral: i32, index_fractional: f32) -> f32 {
    let i = index_integral as usize;
    let a = table[i] as f32;
    let b = table[i + 1] as f32;
    let t = index_fractional;
    a + (b - a) * t
}

#[inline(always)]
pub fn interpolate_wave_hermite(table: &[i16], index_integral: i32, index_fractional: f32) -> f32 {
    let i = index_integral as usize;
    let xm1 = table[i] as f32;
    let x0 = table[i + 1] as f32;
    let x1 = table[i + 2] as f32;
    let x2 = table[i + 3] as f32;
    let c = (x1 - xm1) * 0.5;
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + (x2 - x0) * 0.5;
    let b_neg = w + a;
    let f = index_fractional;
    (((a * f) - b_neg) * f + c) * f + x0
}

/// `WavetableOscillator<wavetable_size, num_waves, approximate_scale>`.
#[derive(Clone, Copy, Default)]
pub struct WavetableOscillator<
    const WAVETABLE_SIZE: usize,
    const NUM_WAVES: usize,
    const APPROXIMATE_SCALE: bool = true,
> {
    phase: f32,
    frequency: f32,
    amplitude: f32,
    waveform: f32,
    lp: f32,
    differentiator: Differentiator,
}

impl<const WAVETABLE_SIZE: usize, const NUM_WAVES: usize, const APPROXIMATE_SCALE: bool>
    WavetableOscillator<WAVETABLE_SIZE, NUM_WAVES, APPROXIMATE_SCALE>
{
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.frequency = 0.0;
        self.amplitude = 0.0;
        self.waveform = 0.0;
        self.lp = 0.0;
        self.differentiator.init();
    }

    pub fn render(
        &mut self,
        frequency: f32,
        amplitude: f32,
        waveform: f32,
        wavetable: &[&[i16]],
        out: &mut [f32],
    ) {
        let size = out.len();
        let frequency = if frequency >= K_MAX_FREQUENCY {
            K_MAX_FREQUENCY
        } else {
            frequency
        };
        let mut amplitude = amplitude * (1.0 - 2.0 * frequency);
        if APPROXIMATE_SCALE {
            amplitude *= 1.0 / (frequency * 131072.0) * (0.95 - frequency);
        }

        let mut frequency_modulation = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut amplitude_modulation = ParameterInterpolator::new(self.amplitude, amplitude, size);
        let mut waveform_modulation =
            ParameterInterpolator::new(self.waveform, waveform * (NUM_WAVES as f32 - 1.0001), size);

        let mut lp = self.lp;
        let mut phase = self.phase;
        for o in out.iter_mut() {
            let f0 = frequency_modulation.next();
            let cutoff = (WAVETABLE_SIZE as f32 * f0).min(1.0);

            let scale = if APPROXIMATE_SCALE {
                1.0
            } else {
                1.0 / (f0 * 131072.0) * (0.95 - f0)
            };

            phase += f0;
            if phase >= 1.0 {
                phase -= 1.0;
            }

            let (waveform_integral, waveform_fractional) =
                integral_fractional(waveform_modulation.next());

            let (p_integral, p_fractional) = integral_fractional(phase * WAVETABLE_SIZE as f32);

            let x0 = interpolate_wave(
                wavetable[waveform_integral as usize],
                p_integral,
                p_fractional,
            );
            let x1 = interpolate_wave(
                wavetable[waveform_integral as usize + 1],
                p_integral,
                p_fractional,
            );

            let s = self
                .differentiator
                .process(cutoff, x0 + (x1 - x0) * waveform_fractional);
            one_pole(&mut lp, s * scale, cutoff * 0.5);
            *o += amplitude_modulation.next() * lp;
        }
        self.lp = lp;
        self.phase = phase;
        self.frequency = frequency_modulation.value;
        self.amplitude = amplitude_modulation.value;
        self.waveform = waveform_modulation.value;
    }
}
