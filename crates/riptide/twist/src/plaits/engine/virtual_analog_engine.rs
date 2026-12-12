// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/virtual_analog_engine.{h,cc}` (Copyright 2016 Emilie Gillet,
//! MIT licence). Virtual analog oscillators; Surge builds `VA_VARIANT == 2`.
use super::{temp, Engine};
use crate::plaits::oscillator::variable_saw_oscillator::VariableSawOscillator;
use crate::plaits::oscillator::variable_shape_oscillator::VariableShapeOscillator;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters, K_MAX_BLOCK_SIZE};

#[derive(Clone, Copy, Default)]
pub struct VirtualAnalogEngine {
    primary: VariableShapeOscillator,
    auxiliary: VariableShapeOscillator,
    sync: VariableShapeOscillator,
    variable_saw: VariableSawOscillator,
    auxiliary_amount: f32,
    xmod_amount: f32,
    temp_buffer: usize,
}

const INTERVALS: [f32; 5] = [0.0, 7.0, 12.0, 19.0, 24.0];

fn compute_detuning(detune: f32) -> f32 {
    let detune = constrain(2.0 * detune - 1.0, -1.0, 1.0);
    let sign = if detune < 0.0 { -1.0 } else { 1.0 };
    let detune = detune * sign * 4.0;
    let (di, df) = integral_fractional(detune);
    let di = di as usize;
    // detune == 4 exactly reads intervals[5] in C++ (one past the end, times a zero
    // fraction); clamp the upper index.
    let a = INTERVALS[di.min(4)];
    let b = INTERVALS[(di + 1).min(4)];
    (a + (b - a) * df) * sign
}

impl Engine for VirtualAnalogEngine {
    fn init(&mut self, allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.primary.init();
        self.auxiliary.init();
        self.sync.init();
        self.variable_saw.init();
        self.auxiliary_amount = 0.0;
        self.xmod_amount = 0.0;
        self.temp_buffer = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
    }

    fn reset(&mut self, _ram: RamPtr) {}

    fn render(
        &mut self,
        p: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        _ae: &mut bool,
        ram: RamPtr,
    ) {
        let size = out.len();
        // SAFETY: engine-owned scratch region.
        let temp_buffer = &mut unsafe { temp(ram, self.temp_buffer) }[..size];

        let sync_amount = p.timbre * p.timbre;
        let auxiliary_detune = compute_detuning(p.harmonics);
        let primary_f = note_to_frequency(p.note);
        let auxiliary_f = note_to_frequency(p.note + auxiliary_detune);
        let primary_sync_f = note_to_frequency(p.note + sync_amount * 48.0);
        let auxiliary_sync_f = note_to_frequency(p.note + auxiliary_detune + sync_amount * 48.0);

        let shape = constrain(p.morph * 1.5, 0.0, 1.0);
        let pw = constrain(0.5 + (p.morph - 0.66) * 1.46, 0.5, 0.995);

        // Render monster sync to AUX.
        self.primary
            .render(true, primary_f, primary_sync_f, pw, shape, out);
        self.auxiliary
            .render(true, auxiliary_f, auxiliary_sync_f, pw, shape, aux);
        for i in 0..size {
            aux[i] = (aux[i] - out[i]) * 0.5;
        }

        // Render double varishape to OUT.
        let square_pw = constrain(1.3 * p.timbre - 0.15, 0.005, 0.5);
        let square_sync_ratio = if p.timbre < 0.5 {
            0.0
        } else {
            (p.timbre - 0.5) * (p.timbre - 0.5) * 4.0 * 48.0
        };
        let square_gain = (p.timbre * 8.0).min(1.0);

        let mut saw_pw = if p.morph < 0.5 {
            p.morph + 0.5
        } else {
            1.0 - (p.morph - 0.5) * 2.0
        };
        saw_pw *= 1.1;
        let saw_pw = constrain(saw_pw, 0.005, 1.0);

        let saw_shape = constrain(10.0 - 21.0 * p.morph, 0.0, 1.0);
        let saw_gain = constrain(8.0 * (1.0 - p.morph), 0.02, 1.0);

        let square_sync_f = note_to_frequency(p.note + square_sync_ratio);

        self.sync
            .render(true, primary_f, square_sync_f, square_pw, 1.0, temp_buffer);
        self.variable_saw
            .render(auxiliary_f, saw_pw, saw_shape, out);

        let norm = 1.0 / square_gain.max(saw_gain);

        let mut square_gain_modulation =
            ParameterInterpolator::new(self.auxiliary_amount, square_gain * 0.3 * norm, size);
        let mut saw_gain_modulation =
            ParameterInterpolator::new(self.xmod_amount, saw_gain * 0.5 * norm, size);

        for i in 0..size {
            out[i] = out[i] * saw_gain_modulation.next()
                + square_gain_modulation.next() * temp_buffer[i];
        }
        self.auxiliary_amount = square_gain_modulation.value;
        self.xmod_amount = saw_gain_modulation.value;
    }
}
