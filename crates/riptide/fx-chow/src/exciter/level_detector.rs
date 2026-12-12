// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/exciter/LevelDetector.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin
//! Chowdhury): a ballistic level detector with a diode rectifier characteristic.
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct LevelDetector {
    tau_attack: f32,
    tau_release: f32,
    exp_factor: f32,
    z: [f32; 2],
}

impl LevelDetector {
    pub fn reset(&mut self, sample_rate: f64) {
        self.exp_factor = (-2.0 * core::f64::consts::PI * 1000.0 / sample_rate) as f32;
        // zero state
        self.z = [0.0; 2];
    }

    pub fn set_attack_time(&mut self, time_ms: f32) {
        self.tau_attack = self.calc_time_constant(time_ms);
    }

    pub fn set_release_time(&mut self, time_ms: f32) {
        self.tau_release = self.calc_time_constant(time_ms);
    }

    fn calc_time_constant(&self, time_ms: f32) -> f32 {
        if time_ms < 1.0e-3 {
            0.0
        } else {
            (self.exp_factor / time_ms).exp()
        }
    }

    #[inline]
    fn diode_rect(x: f32) -> f32 {
        const ALPHA: f32 = 0.05 / 0.0259;
        const BETA: f32 = 0.2;
        25.0 * BETA * ((ALPHA * x).exp() - 1.0)
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32, ch: usize) -> f32 {
        let x = Self::diode_rect(x);
        let tau = if x > self.z[ch] {
            self.tau_attack
        } else {
            self.tau_release
        };
        self.z[ch] = x + tau * (self.z[ch] - x);
        self.z[ch]
    }
}
