// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/physical_modelling/resonator.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Resonator, taken from Rings' code but with fixed position.
use crate::plaits::resources::LUT_STIFFNESS;
use crate::plaits::stmlib::*;

pub const K_MAX_NUM_MODES: usize = 24;
pub const K_MODE_BATCH_SIZE: usize = 4;

/// We render 4 modes simultaneously since there are enough registers to hold all state
/// variables.
#[derive(Clone, Copy)]
pub struct ResonatorSvf<const N: usize> {
    state_1: [f32; N],
    state_2: [f32; N],
}

impl<const N: usize> Default for ResonatorSvf<N> {
    fn default() -> Self {
        ResonatorSvf {
            state_1: [0.0; N],
            state_2: [0.0; N],
        }
    }
}

impl<const N: usize> ResonatorSvf<N> {
    pub fn init(&mut self) {
        self.state_1 = [0.0; N];
        self.state_2 = [0.0; N];
    }

    /// `Process<mode, add>(f, q, gain, in, out, size)`; `mode` is low-pass or band-pass.
    #[inline(always)]
    pub fn process(
        &mut self,
        mode: FilterMode,
        add: bool,
        f: &[f32],
        q: &[f32],
        gain: &[f32],
        input: &[f32],
        out: &mut [f32],
    ) {
        let mut g = [0.0f32; N];
        let mut r = [0.0f32; N];
        let mut r_plus_g = [0.0f32; N];
        let mut h = [0.0f32; N];
        let mut state_1 = [0.0f32; N];
        let mut state_2 = [0.0f32; N];
        let mut gains = [0.0f32; N];
        for i in 0..N {
            g[i] = filter_tan(FrequencyApproximation::Fast, f[i]);
            r[i] = 1.0 / q[i];
            h[i] = 1.0 / (1.0 + r[i] * g[i] + g[i] * g[i]);
            r_plus_g[i] = r[i] + g[i];
            state_1[i] = self.state_1[i];
            state_2[i] = self.state_2[i];
            gains[i] = gain[i];
        }

        for (o, &s_in) in out.iter_mut().zip(input.iter()) {
            let mut s_out = 0.0f32;
            for i in 0..N {
                let hp = (s_in - r_plus_g[i] * state_1[i] - state_2[i]) * h[i];
                let bp = g[i] * hp + state_1[i];
                state_1[i] = g[i] * hp + bp;
                let lp = g[i] * bp + state_2[i];
                state_2[i] = g[i] * bp + lp;
                s_out += gains[i] * (if mode == FilterMode::LowPass { lp } else { bp });
            }
            if add {
                *o += s_out;
            } else {
                *o = s_out;
            }
        }
        self.state_1 = state_1;
        self.state_2 = state_2;
    }
}

#[derive(Clone, Copy, Default)]
pub struct Resonator {
    resolution: usize,
    mode_amplitude: [f32; K_MAX_NUM_MODES],
    mode_filters: [ResonatorSvf<K_MODE_BATCH_SIZE>; K_MAX_NUM_MODES / K_MODE_BATCH_SIZE],
}

#[inline]
fn nth_harmonic_compensation(n: i32, stiffness: f32) -> f32 {
    let mut stiffness = stiffness;
    let mut stretch_factor = 1.0f32;
    for _ in 0..n - 1 {
        stretch_factor += stiffness;
        if stiffness < 0.0 {
            stiffness *= 0.93;
        } else {
            stiffness *= 0.98;
        }
    }
    1.0 / stretch_factor
}

impl Resonator {
    pub fn init(&mut self, position: f32, resolution: usize) {
        self.resolution = resolution.min(K_MAX_NUM_MODES);

        let mut amplitudes = CosineOscillator::default();
        amplitudes.init_approximate(position);

        for i in 0..resolution {
            self.mode_amplitude[i] = amplitudes.next() * 0.25;
        }

        for f in self.mode_filters.iter_mut() {
            f.init();
        }
    }

    pub fn process(
        &mut self,
        f0: f32,
        structure: f32,
        brightness: f32,
        damping: f32,
        input: &[f32],
        out: &mut [f32],
    ) {
        let mut stiffness = interpolate(&LUT_STIFFNESS, structure, 64.0);
        let f0 = f0 * nth_harmonic_compensation(3, stiffness);

        let mut harmonic = f0;
        let mut stretch_factor = 1.0f32;
        let q_sqrt = semitones_to_ratio(damping * 79.7);
        let mut q = 500.0 * q_sqrt * q_sqrt;
        let mut brightness = brightness * (1.0 - structure * 0.3);
        brightness *= 1.0 - damping * 0.3;
        let q_loss = brightness * (2.0 - brightness) * 0.85 + 0.15;

        let mut mode_q = [0.0f32; K_MODE_BATCH_SIZE];
        let mut mode_f = [0.0f32; K_MODE_BATCH_SIZE];
        let mut mode_a = [0.0f32; K_MODE_BATCH_SIZE];
        let mut batch_counter = 0usize;

        let mut batch_processor = 0usize;

        for i in 0..self.resolution {
            let mut mode_frequency = harmonic * stretch_factor;
            if mode_frequency >= 0.499 {
                mode_frequency = 0.499;
            }
            let mode_attenuation = 1.0 - mode_frequency * 2.0;

            mode_f[batch_counter] = mode_frequency;
            mode_q[batch_counter] = 1.0 + mode_frequency * q;
            mode_a[batch_counter] = self.mode_amplitude[i] * mode_attenuation;
            batch_counter += 1;

            if batch_counter == K_MODE_BATCH_SIZE {
                batch_counter = 0;
                self.mode_filters[batch_processor].process(
                    FilterMode::BandPass,
                    true,
                    &mode_f,
                    &mode_q,
                    &mode_a,
                    input,
                    out,
                );
                batch_processor += 1;
            }

            stretch_factor += stiffness;
            if stiffness < 0.0 {
                // Make sure that the partials do not fold back into negative frequencies.
                stiffness *= 0.93;
            } else {
                // This helps adding a few extra partials in the highest frequencies.
                stiffness *= 0.98;
            }
            harmonic += f0;
            q *= q_loss;
        }
    }
}
