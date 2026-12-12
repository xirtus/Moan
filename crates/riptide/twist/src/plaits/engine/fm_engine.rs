// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/fm_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT licence).
//! Classic 2-op FM found in Braids, Rings and Elements, 4x oversampled.
use super::Engine;
use crate::plaits::resources::{LUT_FM_FREQUENCY_QUANTIZER, LUT_SINE};
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters, A0};

#[derive(Clone, Copy, Default)]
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

#[inline(always)]
fn sine_pm(phase: u32, fm: f32) -> f32 {
    let phase = phase.wrapping_add((((fm + 4.0) * 536870912.0) as u32) << 3);
    let integral = (phase >> 22) as usize;
    let fractional = (phase << 10) as f32 / 4294967296.0;
    let a = LUT_SINE[integral];
    let b = LUT_SINE[integral + 1];
    a + (b - a) * fractional
}

const K_OVERSAMPLING: usize = 4;
const FIR_COEFFICIENT: [f32; 4] = [0.02442415, 0.09297315, 0.16712938, 0.21547332];

struct Downsampler {
    head: f32,
    tail: f32,
}

impl Downsampler {
    #[inline(always)]
    fn new(state: f32) -> Self {
        Downsampler {
            head: state,
            tail: 0.0,
        }
    }
    #[inline(always)]
    fn accumulate(&mut self, i: usize, sample: f32) {
        self.head += sample * FIR_COEFFICIENT[3 - (i & 3)];
        self.tail += sample * FIR_COEFFICIENT[i & 3];
    }
    #[inline(always)]
    fn read(&mut self) -> f32 {
        let value = self.head;
        self.head = self.tail;
        self.tail = 0.0;
        value
    }
}

impl Engine for FmEngine {
    fn init(&mut self, _allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.carrier_phase = 0;
        self.modulator_phase = 0;
        self.sub_phase = 0;
        self.previous_carrier_frequency = A0;
        self.previous_modulator_frequency = A0;
        self.previous_amount = 0.0;
        self.previous_feedback = 0.0;
        self.previous_sample = 0.0;
        // sub_fir_ / carrier_fir_ are not set by `Init` in C++: they start at zero
        // (`Default`) and keep their value across re-inits.
    }

    fn reset(&mut self, _ram: RamPtr) {}

    fn render(
        &mut self,
        p: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        _ae: &mut bool,
        _ram: RamPtr,
    ) {
        let size = out.len();
        // 4x oversampling
        let note = p.note - 24.0;

        let ratio = interpolate(&LUT_FM_FREQUENCY_QUANTIZER, p.harmonics, 128.0);

        let modulator_note = note + ratio;
        let target_modulator_frequency = constrain(note_to_frequency(modulator_note), 0.0, 0.5);

        // Reduce the maximum FM index for high pitched notes, to prevent aliasing.
        let mut hf_taming = constrain(1.0 - (modulator_note - 72.0) * 0.025, 0.0, 1.0);
        hf_taming *= hf_taming;

        let mut carrier_frequency = ParameterInterpolator::new(
            self.previous_carrier_frequency,
            note_to_frequency(note),
            size,
        );
        let mut modulator_frequency = ParameterInterpolator::new(
            self.previous_modulator_frequency,
            target_modulator_frequency,
            size,
        );
        let mut amount_modulation = ParameterInterpolator::new(
            self.previous_amount,
            2.0 * p.timbre * p.timbre * hf_taming,
            size,
        );
        let mut feedback_modulation =
            ParameterInterpolator::new(self.previous_feedback, 2.0 * p.morph - 1.0, size);

        let mut carrier_downsampler = Downsampler::new(self.carrier_fir);
        let mut sub_downsampler = Downsampler::new(self.sub_fir);

        for (o, a) in out.iter_mut().zip(aux.iter_mut()) {
            let amount = amount_modulation.next();
            let feedback = feedback_modulation.next();
            let phase_feedback = if feedback < 0.0 {
                0.5 * feedback * feedback
            } else {
                0.0
            };
            let carrier_increment = (4294967296.0f32 * carrier_frequency.next()) as u32;
            let modulator_frequency_now = modulator_frequency.next();

            for j in 0..K_OVERSAMPLING {
                self.modulator_phase = self.modulator_phase.wrapping_add(
                    (4294967296.0f32
                        * modulator_frequency_now
                        * (1.0 + self.previous_sample * phase_feedback)) as u32,
                );
                self.carrier_phase = self.carrier_phase.wrapping_add(carrier_increment);
                self.sub_phase = self.sub_phase.wrapping_add(carrier_increment >> 1);
                let modulator_fb = if feedback > 0.0 {
                    0.25 * feedback * feedback
                } else {
                    0.0
                };
                let modulator = sine_pm(self.modulator_phase, modulator_fb * self.previous_sample);
                let carrier = sine_pm(self.carrier_phase, amount * modulator);
                let sub = sine_pm(self.sub_phase, amount * carrier * 0.25);
                one_pole(&mut self.previous_sample, carrier, 0.05);
                carrier_downsampler.accumulate(j, carrier);
                sub_downsampler.accumulate(j, sub);
            }
            *o = carrier_downsampler.read();
            *a = sub_downsampler.read();
        }
        self.carrier_fir = carrier_downsampler.head;
        self.sub_fir = sub_downsampler.head;
        self.previous_carrier_frequency = carrier_frequency.value;
        self.previous_modulator_frequency = modulator_frequency.value;
        self.previous_amount = amount_modulation.value;
        self.previous_feedback = feedback_modulation.value;
    }
}
