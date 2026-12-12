// SPDX-License-Identifier: MIT
//! Plaits `VirtualAnalogEngine` (VA_VARIANT 2): two variable-shape oscillators with sync and
//! detuning, plus a sync'd square and variable saw on AUX... (as upstream).

use crate::lumen::plaits::osc::{VariableSawOscillator, VariableShapeOscillator};
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, MAX_BLOCK_SIZE};
use crate::lumen::stmlib::*;

const INTERVALS: [f32; 5] = [0.0, 7.01, 12.01, 19.01, 24.01];

#[inline]
fn squash(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

#[derive(Default)]
pub struct VirtualAnalogEngine {
    primary: VariableShapeOscillator,
    auxiliary: VariableShapeOscillator,
    sync: VariableShapeOscillator,
    variable_saw: VariableSawOscillator,
    auxiliary_amount: f32,
    xmod_amount: f32,
    temp_buffer: [f32; MAX_BLOCK_SIZE],
}

pub(crate) fn compute_detuning(detune: f32) -> f32 {
    let mut detune = 2.05 * detune - 1.025;
    detune = constrain(detune, -1.0, 1.0);
    let sign = if detune < 0.0 { -1.0 } else { 1.0 };
    detune = detune * sign * 3.9999;
    let (i, f) = integral_fractional(detune);
    let a = INTERVALS[i as usize];
    let b = INTERVALS[i as usize + 1];
    (a + (b - a) * squash(squash(f))) * sign
}

impl Engine for VirtualAnalogEngine {
    fn init(&mut self) {
        self.primary.init(0.0);
        self.auxiliary.init(0.25);
        self.sync.init(0.0);
        self.variable_saw.init();
        self.auxiliary_amount = 0.0;
        self.xmod_amount = 0.0;
    }

    fn reset(&mut self) {}

    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _already_enveloped: &mut bool) {
        let size = out.len();
        let sync_amount = p.timbre * p.timbre;
        let auxiliary_detune = compute_detuning(p.harmonics);
        let primary_f = note_to_frequency(p.note);
        let auxiliary_f = note_to_frequency(p.note + auxiliary_detune);
        let primary_sync_f = note_to_frequency(p.note + sync_amount * 48.0);
        let auxiliary_sync_f = note_to_frequency(p.note + auxiliary_detune + sync_amount * 48.0);

        let shape = constrain(p.morph * 1.5, 0.0, 1.0);
        let pw = constrain(0.5 + (p.morph - 0.66) * 1.46, 0.5, 0.995);

        self.primary.render(true, primary_f, primary_sync_f, pw, shape, out);
        self.auxiliary.render(true, auxiliary_f, auxiliary_sync_f, pw, shape, aux);
        for i in 0..size {
            aux[i] = (aux[i] - out[i]) * 0.5;
        }

        let square_pw = constrain(1.3 * p.timbre - 0.15, 0.005, 0.5);
        let square_sync_ratio = if p.timbre < 0.5 { 0.0 } else { (p.timbre - 0.5) * (p.timbre - 0.5) * 4.0 * 48.0 };
        let square_gain = (p.timbre * 8.0).min(1.0);

        let mut saw_pw = if p.morph < 0.5 { p.morph + 0.5 } else { 1.0 - (p.morph - 0.5) * 2.0 };
        saw_pw *= 1.1;
        saw_pw = constrain(saw_pw, 0.005, 1.0);
        let saw_shape = constrain(10.0 - 21.0 * p.morph, 0.0, 1.0);
        let saw_gain = constrain(8.0 * (1.0 - p.morph), 0.02, 1.0);

        let square_sync_f = note_to_frequency(p.note + square_sync_ratio);
        let temp = &mut self.temp_buffer[..size];
        self.sync.render(true, primary_f, square_sync_f, square_pw, 1.0, temp);
        self.variable_saw.render(auxiliary_f, saw_pw, saw_shape, out);

        let norm = 1.0 / square_gain.max(saw_gain);
        let mut sq = ParameterInterpolator::new(self.auxiliary_amount, square_gain * 0.3 * norm, size);
        let mut sw = ParameterInterpolator::new(self.xmod_amount, saw_gain * 0.5 * norm, size);
        for i in 0..size {
            out[i] = out[i] * sw.next() + sq.next() * temp[i];
        }
        sq.done(&mut self.auxiliary_amount);
        sw.done(&mut self.xmod_amount);
    }
}
