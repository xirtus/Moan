// SPDX-License-Identifier: MIT
//! Plaits `FMEngine`: two-operator phase modulation with feedback and a sub oscillator,
//! 4x oversampled.

use crate::lumen::plaits::resources::*;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, A0};
use crate::lumen::stmlib::*;

/// C `static_cast<uint32_t>(float)` as GCC does it on x86-64 (via a 64-bit conversion).
#[inline(always)]
pub fn f2u32(x: f32) -> u32 {
    (x as i64) as u32
}

const OVERSAMPLING: usize = 4;
const FIR: [f32; 4] = [0.02442415, 0.09297315, 0.16712938, 0.21547332];

struct Downsampler {
    head: f32,
    tail: f32,
}

impl Downsampler {
    #[inline]
    fn accumulate(&mut self, i: usize, s: f32) {
        self.head += s * FIR[3 - (i & 3)];
        self.tail += s * FIR[i & 3];
    }
    #[inline]
    fn read(&mut self) -> f32 {
        let v = self.head;
        self.head = self.tail;
        self.tail = 0.0;
        v
    }
}

#[derive(Default)]
pub struct FmEngine {
    carrier_phase: u32,
    modulator_phase: u32,
    sub_phase: u32,
    previous_carrier_frequency: f32,
    previous_modulator_frequency: f32,
    previous_amount: f32,
    previous_feedback: f32,
    previous_sample: f32,
    sub_fir: f32,
    carrier_fir: f32,
}

#[inline]
fn sine_pm(mut phase: u32, fm: f32) -> f32 {
    phase = phase.wrapping_add(f2u32((fm + 4.0) * 536870912.0) << 3);
    let integral = (phase >> 22) as usize;
    let fractional = (phase << 10) as f32 / 4294967296.0;
    let a = LUT_SINE[integral];
    let b = LUT_SINE[integral + 1];
    a + (b - a) * fractional
}

impl Engine for FmEngine {
    fn init(&mut self) {
        self.carrier_phase = 0;
        self.modulator_phase = 0;
        self.sub_phase = 0;
        self.previous_carrier_frequency = A0;
        self.previous_modulator_frequency = A0;
        self.previous_amount = 0.0;
        self.previous_feedback = 0.0;
        self.previous_sample = 0.0;
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let size = out.len();
        let note = p.note - 24.0;
        let ratio = interpolate(&LUT_FM_FREQUENCY_QUANTIZER, p.harmonics, 128.0);
        let modulator_note = note + ratio;
        let target_modulator_frequency = constrain(note_to_frequency(modulator_note), 0.0, 0.5);
        let mut hf_taming = constrain(1.0 - (modulator_note - 72.0) * 0.025, 0.0, 1.0);
        hf_taming *= hf_taming;

        let mut carrier_frequency = ParameterInterpolator::new(self.previous_carrier_frequency, note_to_frequency(note), size);
        let mut modulator_frequency = ParameterInterpolator::new(self.previous_modulator_frequency, target_modulator_frequency, size);
        let mut amount_mod = ParameterInterpolator::new(self.previous_amount, 2.0 * p.timbre * p.timbre * hf_taming, size);
        let mut feedback_mod = ParameterInterpolator::new(self.previous_feedback, 2.0 * p.morph - 1.0, size);
        let mut carrier_ds = Downsampler { head: self.carrier_fir, tail: 0.0 };
        let mut sub_ds = Downsampler { head: self.sub_fir, tail: 0.0 };

        for i in 0..size {
            let amount = amount_mod.next();
            let feedback = feedback_mod.next();
            let phase_feedback = if feedback < 0.0 { 0.5 * feedback * feedback } else { 0.0 };
            let carrier_increment = f2u32(4294967296.0 * carrier_frequency.next());
            let mf = modulator_frequency.next();
            for j in 0..OVERSAMPLING {
                self.modulator_phase = self.modulator_phase.wrapping_add(f2u32(4294967296.0 * mf * (1.0 + self.previous_sample * phase_feedback)));
                self.carrier_phase = self.carrier_phase.wrapping_add(carrier_increment);
                self.sub_phase = self.sub_phase.wrapping_add(carrier_increment >> 1);
                let modulator_fb = if feedback > 0.0 { 0.25 * feedback * feedback } else { 0.0 };
                let modulator = sine_pm(self.modulator_phase, modulator_fb * self.previous_sample);
                let carrier = sine_pm(self.carrier_phase, amount * modulator);
                let sub = sine_pm(self.sub_phase, amount * carrier * 0.25);
                one_pole(&mut self.previous_sample, carrier, 0.05);
                carrier_ds.accumulate(j, carrier);
                sub_ds.accumulate(j, sub);
            }
            out[i] = carrier_ds.read();
            aux[i] = sub_ds.read();
        }
        self.carrier_fir = carrier_ds.head;
        self.sub_fir = sub_ds.head;
        carrier_frequency.done(&mut self.previous_carrier_frequency);
        modulator_frequency.done(&mut self.previous_modulator_frequency);
        amount_mod.done(&mut self.previous_amount);
        feedback_mod.done(&mut self.previous_feedback);
    }
}
