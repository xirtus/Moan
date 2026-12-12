// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/shared/StateVariableFilter.h/.cpp` (Surge XT, GPL-3.0-or-later; ChowDSP,
//! after the JUCE `dsp::StateVariableTPTFilter`).
//!
//! A TPT state variable filter (Zavalishin) with low, band and high-pass outputs and 12 dB/oct
//! slopes. The bandpass gain can exceed 0 dB (multiply by R2 for the classic 0 dB bandpass).
use alloc::vec;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvfType {
    Lowpass,
    Bandpass,
    Highpass,
}

pub struct StateVariableFilter {
    g: f32,
    h: f32,
    r2: f32,
    gh: f32,
    gp_r2: f32,
    g2: f32,
    s1: Vec<f32>,
    s2: Vec<f32>,
    sample_rate: f64,
    cutoff_frequency: f32,
    resonance: f32,
}

impl Default for StateVariableFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl StateVariableFilter {
    pub fn new() -> Self {
        let mut f = StateVariableFilter {
            g: 0.0,
            h: 0.0,
            r2: 0.0,
            gh: 0.0,
            gp_r2: 0.0,
            g2: 0.0,
            s1: vec![0.0; 2],
            s2: vec![0.0; 2],
            sample_rate: 44100.0,
            cutoff_frequency: 1000.0,
            resonance: (1.0 / 2.0f64.sqrt()) as f32,
        };
        f.update();
        f
    }

    pub fn set_cutoff_frequency(&mut self, hz: f32) {
        self.cutoff_frequency = hz;
        self.update();
    }

    pub fn set_resonance(&mut self, r: f32) {
        self.resonance = r;
        self.update();
    }

    pub fn get_cutoff_frequency(&self) -> f32 {
        self.cutoff_frequency
    }
    pub fn get_resonance(&self) -> f32 {
        self.resonance
    }

    pub fn prepare(&mut self, sr: f32, num_channels: usize) {
        self.sample_rate = sr as f64;
        self.s1.resize(num_channels, 0.0);
        self.s2.resize(num_channels, 0.0);
        self.reset();
        self.update();
    }

    pub fn reset(&mut self) {
        self.reset_to(0.0);
    }

    pub fn reset_to(&mut self, v: f32) {
        for x in self.s1.iter_mut() {
            *x = v;
        }
        for x in self.s2.iter_mut() {
            *x = v;
        }
    }

    #[inline]
    pub fn process_sample(&mut self, ty: SvfType, channel: usize, input: f32) -> f32 {
        let ls1 = &mut self.s1[channel];
        let ls2 = &mut self.s2[channel];
        let y_t = (input - *ls1 * self.gp_r2 - *ls2) * self.gh;
        *ls1 += y_t + y_t;
        let g_a = (*ls1 - y_t) * self.g;
        *ls2 += g_a + g_a;
        match ty {
            SvfType::Lowpass => *ls2 - g_a,
            SvfType::Bandpass => *ls1 - y_t,
            SvfType::Highpass => y_t / self.g,
        }
    }

    fn update(&mut self) {
        self.g =
            (core::f64::consts::PI * self.cutoff_frequency as f64 / self.sample_rate).tan() as f32;
        self.r2 = 1.0 / self.resonance;
        self.h = 1.0 / (1.0 + self.r2 * self.g + self.g * self.g);
        self.gh = self.g * self.h;
        self.g2 = 2.0 * self.g;
        self.gp_r2 = self.g + self.r2;
    }
}
