// SPDX-License-Identifier: MIT
//! Plaits `WaveshapingEngine`: slope oscillator into a waveshaper and wavefolder.

use crate::lumen::plaits::osc::{Oscillator, Shape};
use crate::lumen::plaits::resources::*;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters};
use crate::lumen::stmlib::*;

#[derive(Default)]
pub struct WaveshapingEngine {
    slope: Oscillator,
    triangle: Oscillator,
    previous_shape: f32,
    previous_wavefolder_gain: f32,
    previous_overtone_gain: f32,
}

fn tame(mut f0: f32, harmonics: f32, order: f32) -> f32 {
    f0 *= harmonics;
    let max_f = 0.5 / order;
    let max_amount = constrain(1.0 - (f0 - max_f) / (0.5 - max_f), 0.0, 1.0);
    max_amount * max_amount * max_amount
}

fn ws_table(i: i32) -> &'static [i16; 257] {
    match i {
        0 => &LUT_WS_INVERSE_TAN,
        1 => &LUT_WS_INVERSE_SIN,
        2 => &LUT_WS_LINEAR,
        3 => &LUT_WS_BUMP,
        _ => &LUT_WS_DOUBLE_BUMP,
    }
}

impl Engine for WaveshapingEngine {
    fn init(&mut self) {
        self.slope.init();
        self.triangle.init();
        self.previous_shape = 0.0;
        self.previous_wavefolder_gain = 0.0;
        self.previous_overtone_gain = 0.0;
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let size = out.len();
        let f0 = note_to_frequency(p.note);
        let pw = p.morph * 0.45 + 0.5;
        self.slope.render(Shape::Slope, f0, pw, None, out);
        self.triangle.render(Shape::Slope, f0, 0.5, None, aux);

        let slope = 3.0 + (p.morph - 0.5).abs() * 5.0;
        let shape_amount = (p.harmonics - 0.5).abs() * 2.0;
        let shape_amount_attenuation = tame(f0, slope, 16.0);
        let wavefolder_gain = p.timbre;
        let wavefolder_gain_attenuation = tame(f0, slope * (3.0 + shape_amount * shape_amount_attenuation * 5.0), 12.0);

        let mut shape_mod = ParameterInterpolator::new(self.previous_shape, 0.5 + (p.harmonics - 0.5) * shape_amount_attenuation, size);
        let mut wf_mod = ParameterInterpolator::new(self.previous_wavefolder_gain, 0.03 + 0.46 * wavefolder_gain * wavefolder_gain_attenuation, size);
        let overtone_gain = p.timbre * (2.0 - p.timbre);
        let mut ot_mod = ParameterInterpolator::new(self.previous_overtone_gain, overtone_gain * (2.0 - overtone_gain), size);

        for i in 0..size {
            let (si, sf) = integral_fractional(shape_mod.next() * 3.9999);
            let s1 = ws_table(si);
            let s2 = ws_table(si + 1);
            let (wi, wf) = integral_fractional(127.0 * out[i] + 128.0);
            let wi = (wi & 255) as usize;
            let x0 = s1[wi] as f32 / 32768.0;
            let x1 = s1[wi + 1] as f32 / 32768.0;
            let x = x0 + (x1 - x0) * wf;
            let y0 = s2[wi] as f32 / 32768.0;
            let y1 = s2[wi + 1] as f32 / 32768.0;
            let y = y0 + (y1 - y0) * wf;
            let mix = x + (y - x) * sf;
            let index = mix * wf_mod.next() + 0.5;
            let fold = interpolate_hermite(&LUT_FOLD[1..], index, 512.0);
            let fold_2 = -interpolate_hermite(&LUT_FOLD_2[1..], index, 512.0);
            let sine = interpolate_wrap(&LUT_SINE, aux[i] * 0.25 + 0.5, 1024.0);
            out[i] = fold;
            aux[i] = sine + (fold_2 - sine) * ot_mod.next();
        }
        shape_mod.done(&mut self.previous_shape);
        wf_mod.done(&mut self.previous_wavefolder_gain);
        ot_mod.done(&mut self.previous_overtone_gain);
    }
}
