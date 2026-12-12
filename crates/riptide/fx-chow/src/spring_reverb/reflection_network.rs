// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/spring_reverb/ReflectionNetwork.h` (Surge XT, GPL-3.0-or-later; Jatin
//! Chowdhury): the spring reverb's early reflections, four Lagrange-interpolated delays mixed
//! through a Householder matrix and a shelving damping filter.
//!
//! As upstream, the single shelf filter is shared by both channels (its state runs through the
//! left and then the right sample).
use crate::shared::delay_line::{DelayLine, InterpLagrange3rd};
use crate::shared::iir::ShelfFilter;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

type ReflectionDelay = DelayLine<f32, InterpLagrange3rd>;

/// Surge `vSum`: `(x0 + x2) + (x1 + x3)`.
#[inline]
fn v_sum(x: [f32; 4]) -> f32 {
    (x[0] + x[2]) + (x[1] + x[3])
}

pub struct ReflectionNetwork {
    fs: f32,
    delays: [ReflectionDelay; 4],
    feedback: [f32; 4],
    shelf_filter: ShelfFilter,
}

impl Default for ReflectionNetwork {
    fn default() -> Self {
        ReflectionNetwork {
            fs: 48000.0,
            delays: [
                ReflectionDelay::new(1 << 18),
                ReflectionDelay::new(1 << 18),
                ReflectionDelay::new(1 << 18),
                ReflectionDelay::new(1 << 18),
            ],
            feedback: [0.0; 4],
            shelf_filter: ShelfFilter::default(),
        }
    }
}

impl ReflectionNetwork {
    pub fn prepare(&mut self, sample_rate: f32, _samples_per_block: usize) {
        self.fs = sample_rate;
        for d in self.delays.iter_mut() {
            d.prepare(2);
        }
        self.shelf_filter.reset();
    }

    pub fn set_params(&mut self, reverb_size: f32, t60: f32, mix: f32, damping: f32) {
        const BASE_DELAYS_SEC: [f32; 4] = [0.07, 0.17, 0.23, 0.29];
        for i in 0..4 {
            let delay_samples = BASE_DELAYS_SEC[i] * reverb_size * self.fs;
            self.delays[i].set_delay(delay_samples);
            let mut fb = 0.001f32.powf(delay_samples / (t60 * self.fs));
            fb *= 0.23 * mix * (0.735 + 0.235 * reverb_size);
            self.feedback[i] = fb;
        }
        let damp_db = -1.0 - 9.0 * damping;
        let damp_lin = 10.0f64.powf(0.05 * damp_db as f64) as f32;
        self.shelf_filter.calc_coefs(1.0, damp_lin, 800.0, self.fs);
    }

    #[inline]
    pub fn pop_sample(&mut self, ch: usize) -> f32 {
        let mut out = [0.0f32; 4];
        for i in 0..4 {
            out[i] = self.delays[i].pop_sample(ch);
        }
        // householder matrix
        const HOUSEHOLDER_FACTOR: f32 = -2.0 / 4.0;
        let sum_xhh = v_sum(out) * HOUSEHOLDER_FACTOR;
        for i in 0..4 {
            out[i] = (out[i] + sum_xhh) * self.feedback[i];
        }
        self.shelf_filter.process_sample(v_sum(out) / 4.0)
    }

    #[inline]
    pub fn push_sample(&mut self, ch: usize, x: f32) {
        for d in self.delays.iter_mut() {
            d.push_sample(ch, x);
        }
    }
}
