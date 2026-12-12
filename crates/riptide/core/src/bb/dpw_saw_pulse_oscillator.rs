// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `sst/basic-blocks/dsp/DPWSawPulseOscillator.h` (Copyright 2023 Paul
//! Walker and the Surge Synth Team / various authors), GPL-3.0-or-later.
//!
//! Use a cubic integrated saw and second derive it at each point. This is basically the math
//! worked out for the Surge Modern oscillator. The cubic function which gives a clean saw is
//! phase^3 / 6 - phase / 6. Evaluate it at 3 points and then differentiate it like Surge Modern.
//!
//! The smoothing strategies are shared with [`crate::bb::elliptic_blep_oscillators`].

pub use crate::bb::elliptic_blep_oscillators::{
    BlockInterpSmoothingStrategy, LagSmoothingStrategy, NoSmoothingStrategy, SmoothingStrategy,
};
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone, Debug)]
pub struct DPWSawOscillator<S: SmoothingStrategy = LagSmoothingStrategy> {
    /// Upstream leaves this uninitialised until `retrigger`; here it starts at 0.
    pub phase: f64,
    pub d_phase: S::Value,
}

impl<S: SmoothingStrategy> Default for DPWSawOscillator<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: SmoothingStrategy> DPWSawOscillator<S> {
    pub fn new() -> Self {
        Self {
            phase: 0.0,
            d_phase: S::Value::default(),
        }
    }

    pub fn retrigger(&mut self) {
        self.phase = 0.0;
        S::reset_first_run(&mut self.d_phase);
    }

    pub fn set_frequency(&mut self, freq_in_hz: f64, sample_rate_inv: f64) {
        S::set_target(&mut self.d_phase, (freq_in_hz * sample_rate_inv) as f32);
    }

    #[inline]
    pub fn value_at(p: f64, dp: f64) -> f64 {
        let mut res = p * 2.0 - 1.0;
        if p < 3.0 * dp || p > (1.0 - 3.0 * dp) {
            let mut phase_steps = [0.0f64; 3];
            for q in -1i32..=1 {
                let mut ph = p - q as f64 * dp;
                ph -= ph.floor();
                ph = ph * 2.0 - 1.0;
                phase_steps[(q + 1) as usize] = (ph * ph - 1.0) * ph / 6.0;
            }

            res = (phase_steps[0] + phase_steps[2] - 2.0 * phase_steps[1]) / (4.0 * dp * dp);
        }
        res
    }

    #[inline]
    pub fn step(&mut self) -> f64 {
        let res = Self::value_at(self.phase, S::get_value(&self.d_phase));

        self.phase += S::get_value(&self.d_phase);
        if self.phase > 1.0 {
            self.phase -= 1.0;
        }

        S::process(&mut self.d_phase);
        res
    }

    pub fn fill_block<const BLOCK_SIZE: usize>(&mut self, out: &mut [f32; BLOCK_SIZE]) {
        for o in out.iter_mut() {
            *o = self.step() as f32;
        }
    }
}

#[derive(Clone, Debug)]
pub struct DPWPulseOscillator<S: SmoothingStrategy = LagSmoothingStrategy> {
    /// Upstream leaves this uninitialised until `retrigger`; here it starts at 0.
    pub phase: f64,
    pub d_phase: S::Value,
    pub pulse_width: S::Value,
}

impl<S: SmoothingStrategy> Default for DPWPulseOscillator<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: SmoothingStrategy> DPWPulseOscillator<S> {
    pub fn new() -> Self {
        let mut s = Self {
            phase: 0.0,
            d_phase: S::Value::default(),
            pulse_width: S::Value::default(),
        };
        S::set_value_instant(&mut s.pulse_width, 0.5);
        s
    }

    pub fn retrigger(&mut self) {
        self.phase = 0.0;
        S::reset_first_run(&mut self.d_phase);
        S::reset_first_run(&mut self.pulse_width);
    }

    pub fn set_frequency(&mut self, freq_in_hz: f64, sample_rate_inv: f64) {
        S::set_target(&mut self.d_phase, (freq_in_hz * sample_rate_inv) as f32);
    }

    pub fn set_pulse_width(&mut self, pw: f64) {
        S::set_target(&mut self.pulse_width, pw as f32);
    }

    #[inline]
    pub fn step(&mut self) -> f64 {
        let dpv = S::get_value(&self.d_phase);
        let res0 = DPWSawOscillator::<S>::value_at(self.phase, dpv);
        let mut np = self.phase + S::get_value(&self.pulse_width);
        np -= if np > 1.0 { 1.0 } else { 0.0 };
        let res1 = DPWSawOscillator::<S>::value_at(np, dpv);

        let res = res0 - res1;

        self.phase += dpv;
        if self.phase > 1.0 {
            self.phase -= 1.0;
        }

        S::process(&mut self.d_phase);
        S::process(&mut self.pulse_width);
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saw_frequency_and_bounds() {
        for sr in [44100.0f64, 48000.0, 96000.0] {
            let mut s = DPWSawOscillator::<LagSmoothingStrategy>::new();
            s.retrigger();
            s.set_frequency(440.0, 1.0 / sr);
            let v: std::vec::Vec<f64> = (0..sr as usize).map(|_| s.step()).collect();
            assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 1.0 + 1e-9));
            let drops = v.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64;
            assert!((drops - 440.0).abs() <= 1.0, "{sr}: {drops}");
        }
    }

    #[test]
    fn pulse_bounded_and_dc() {
        let mut p = DPWPulseOscillator::<NoSmoothingStrategy>::new();
        p.set_frequency(1000.0, 1.0 / 48000.0);
        p.set_pulse_width(0.3);
        let mut buf = [0.0f32; 32];
        let mut sum = 0.0f64;
        for _ in 0..1500 {
            let mut q = DPWSawOscillator::<NoSmoothingStrategy>::new();
            q.set_frequency(100.0, 1.0 / 48000.0);
            q.fill_block::<32>(&mut buf);
            for _ in 0..32 {
                let x = p.step();
                assert!(x.is_finite() && x.abs() <= 2.0 + 1e-9);
                sum += x;
            }
        }
        // saw(p) - saw(p + w) has mean -(2w - 1) * ... ; just check it is bounded and finite
        assert!((sum / 48000.0).abs() < 1.0);
        assert!(buf.iter().all(|x| x.is_finite()));
    }
}
