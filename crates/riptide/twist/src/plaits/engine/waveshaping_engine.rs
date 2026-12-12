// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/waveshaping_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Slope oscillator into a waveshaper and wavefolder.
use super::Engine;
use crate::plaits::oscillator::oscillator::{Oscillator, OscillatorShape};
use crate::plaits::resources::*;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters};

/// `lookup_table_i16_table` (the last waveshaper appears twice in the C++ table).
static LOOKUP_TABLE_I16_TABLE: [&[i16; 257]; 6] = [
    &LUT_WS_INVERSE_TAN,
    &LUT_WS_INVERSE_SIN,
    &LUT_WS_LINEAR,
    &LUT_WS_BUMP,
    &LUT_WS_DOUBLE_BUMP,
    &LUT_WS_DOUBLE_BUMP,
];

#[derive(Clone, Copy, Default)]
pub struct WaveshapingEngine {
    slope: Oscillator,
    triangle: Oscillator,
    previous_shape: f32,
    previous_wavefolder_gain: f32,
    previous_overtone_gain: f32,
}

fn tame(f0: f32, harmonics: f32, order: f32) -> f32 {
    let f0 = f0 * harmonics;
    let max_f = 0.5 / order;
    let max_amount = constrain(1.0 - (f0 - max_f) / (0.5 - max_f), 0.0, 1.0);
    max_amount * max_amount * max_amount
}

impl Engine for WaveshapingEngine {
    fn init(&mut self, _allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.slope.init();
        self.triangle.init();
        self.previous_shape = 0.0;
        self.previous_wavefolder_gain = 0.0;
        self.previous_overtone_gain = 0.0;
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
        let root = p.note;

        let f0 = note_to_frequency(root);
        let pw = p.morph * 0.45 + 0.5;

        // Start from bandlimited slope signal.
        self.slope.render(OscillatorShape::Slope, f0, pw, out);
        self.triangle.render(OscillatorShape::Slope, f0, 0.5, aux);

        // Try to estimate how rich the spectrum is, and reduce the range of the
        // waveshaping control accordingly.
        let slope = 3.0 + (p.morph - 0.5).abs() * 5.0;
        let shape_amount = (p.harmonics - 0.5).abs() * 2.0;
        let shape_amount_attenuation = tame(f0, slope, 16.0);
        let wavefolder_gain = p.timbre;
        let wavefolder_gain_attenuation = tame(
            f0,
            slope * (3.0 + shape_amount * shape_amount_attenuation * 5.0),
            12.0,
        );

        let mut shape_modulation = ParameterInterpolator::new(
            self.previous_shape,
            0.5 + (p.harmonics - 0.5) * shape_amount_attenuation,
            size,
        );
        let mut wf_gain_modulation = ParameterInterpolator::new(
            self.previous_wavefolder_gain,
            0.03 + 0.46 * wavefolder_gain * wavefolder_gain_attenuation,
            size,
        );
        let overtone_gain = p.timbre * (2.0 - p.timbre);
        let mut overtone_gain_modulation = ParameterInterpolator::new(
            self.previous_overtone_gain,
            overtone_gain * (2.0 - overtone_gain),
            size,
        );

        for i in 0..size {
            let shape = shape_modulation.next() * 3.9999;
            let (shape_integral, shape_fractional) = integral_fractional(shape);

            let shape_1 = LOOKUP_TABLE_I16_TABLE[shape_integral as usize];
            let shape_2 = LOOKUP_TABLE_I16_TABLE[shape_integral as usize + 1];

            let ws_index = 127.0 * out[i] + 128.0;
            let (ws_index_integral, ws_index_fractional) = integral_fractional(ws_index);
            let wi = (ws_index_integral & 255) as usize;

            let x0 = shape_1[wi] as f32 / 32768.0;
            let x1 = shape_1[wi + 1] as f32 / 32768.0;
            let x = x0 + (x1 - x0) * ws_index_fractional;

            let y0 = shape_2[wi] as f32 / 32768.0;
            let y1 = shape_2[wi + 1] as f32 / 32768.0;
            let y = y0 + (y1 - y0) * ws_index_fractional;

            let mix = x + (y - x) * shape_fractional;
            let index = mix * wf_gain_modulation.next() + 0.5;
            let fold = interpolate_hermite(&LUT_FOLD, 1, index, 512.0);
            let fold_2 = -interpolate_hermite(&LUT_FOLD_2, 1, index, 512.0);

            let sine = interpolate_wrap(&LUT_SINE, aux[i] * 0.25 + 0.5, 1024.0);
            out[i] = fold;
            aux[i] = sine + (fold_2 - sine) * overtone_gain_modulation.next();
        }
        self.previous_shape = shape_modulation.value;
        self.previous_wavefolder_gain = wf_gain_modulation.value;
        self.previous_overtone_gain = overtone_gain_modulation.value;
    }
}
