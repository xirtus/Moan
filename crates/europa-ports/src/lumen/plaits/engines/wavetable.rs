// SPDX-License-Identifier: MIT
//! Plaits `WavetableEngine`: 8x8x4 (+mirrored) banks of integrated waves, trilinear morphing.

use crate::bogaudio::dsp::f2i32;
use crate::lumen::plaits::osc::{interpolate_wave_hermite, Differentiator};
use crate::lumen::plaits::resources::WAV_INTEGRATED_WAVES;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, A0};
use crate::lumen::stmlib::*;

const TABLE_SIZE: usize = 256;
const TABLE_SIZE_F: f32 = TABLE_SIZE as f32;

#[derive(Default)]
pub struct WavetableEngine {
    phase: f32,
    x_pre_lp: f32,
    y_pre_lp: f32,
    z_pre_lp: f32,
    x_lp: f32,
    y_lp: f32,
    z_lp: f32,
    previous_x: f32,
    previous_y: f32,
    previous_z: f32,
    previous_f0: f32,
    diff_out: Differentiator,
}

#[inline]
fn clamp_amount(mut x: f32, amount: f32) -> f32 {
    x -= 0.5;
    x *= amount;
    x = constrain(x, -0.5, 0.5);
    x + 0.5
}

#[inline]
fn read_wave(x: i32, y: i32, z: i32, randomize: i32, pi: i32, pf: f32) -> f32 {
    let wave = ((x + y * 8 + z * 64) * randomize) % 192;
    interpolate_wave_hermite(&WAV_INTEGRATED_WAVES[wave as usize * (TABLE_SIZE + 4)..], pi, pf)
}

impl Engine for WavetableEngine {
    fn init(&mut self) {
        self.phase = 0.0;
        self.x_lp = 0.0;
        self.y_lp = 0.0;
        self.z_lp = 0.0;
        self.x_pre_lp = 0.0;
        self.y_pre_lp = 0.0;
        self.z_pre_lp = 0.0;
        self.previous_x = 0.0;
        self.previous_y = 0.0;
        self.previous_z = 0.0;
        self.previous_f0 = A0;
        self.diff_out.init();
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let size = out.len();
        let f0 = note_to_frequency(p.note);
        one_pole(&mut self.x_pre_lp, p.timbre * 6.9999, 0.2);
        one_pole(&mut self.y_pre_lp, p.morph * 6.9999, 0.2);
        one_pole(&mut self.z_pre_lp, p.harmonics * 6.9999, 0.05);
        let (x, y, z) = (self.x_pre_lp, self.y_pre_lp, self.z_pre_lp);
        let quantization = (z - 3.0).max(0.0).min(1.0);
        let lp_coefficient = (2.0 * f0 * (4.0 - 3.0 * quantization)).max(0.01).min(0.1);
        let (xi, mut xf) = integral_fractional(x);
        let (yi, mut yf) = integral_fractional(y);
        let (zi, mut zf) = integral_fractional(z);
        xf += quantization * (clamp_amount(xf, 16.0) - xf);
        yf += quantization * (clamp_amount(yf, 16.0) - yf);
        zf += quantization * (clamp_amount(zf, 16.0) - zf);
        let mut xm = ParameterInterpolator::new(self.previous_x, xi as f32 + xf, size);
        let mut ym = ParameterInterpolator::new(self.previous_y, yi as f32 + yf, size);
        let mut zm = ParameterInterpolator::new(self.previous_z, zi as f32 + zf, size);
        let mut fm = ParameterInterpolator::new(self.previous_f0, f0, size);
        for i in 0..size {
            let f0 = fm.next();
            let gain = (1.0 / (f0 * 131072.0)) * (0.95 - f0);
            let cutoff = (TABLE_SIZE_F * f0).min(1.0);
            one_pole(&mut self.x_lp, xm.next(), lp_coefficient);
            one_pole(&mut self.y_lp, ym.next(), lp_coefficient);
            one_pole(&mut self.z_lp, zm.next(), lp_coefficient);
            let (xi, xf) = integral_fractional(self.x_lp);
            let (yi, yf) = integral_fractional(self.y_lp);
            let (zi, zf) = integral_fractional(self.z_lp);
            self.phase += f0;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let (pi, pf) = integral_fractional(self.phase * TABLE_SIZE_F);
            let (x0, x1, y0, y1) = (xi, xi + 1, yi, yi + 1);
            let (mut z0, mut z1) = (zi, zi + 1);
            if z0 >= 4 {
                z0 = 7 - z0;
            }
            if z1 >= 4 {
                z1 = 7 - z1;
            }
            let r0 = if z0 == 3 { 101 } else { 1 };
            let r1 = if z1 == 3 { 101 } else { 1 };
            let x0y0z0 = read_wave(x0, y0, z0, r0, pi, pf);
            let x1y0z0 = read_wave(x1, y0, z0, r0, pi, pf);
            let xy0z0 = x0y0z0 + (x1y0z0 - x0y0z0) * xf;
            let x0y1z0 = read_wave(x0, y1, z0, r0, pi, pf);
            let x1y1z0 = read_wave(x1, y1, z0, r0, pi, pf);
            let xy1z0 = x0y1z0 + (x1y1z0 - x0y1z0) * xf;
            let xyz0 = xy0z0 + (xy1z0 - xy0z0) * yf;
            let x0y0z1 = read_wave(x0, y0, z1, r1, pi, pf);
            let x1y0z1 = read_wave(x1, y0, z1, r1, pi, pf);
            let xy0z1 = x0y0z1 + (x1y0z1 - x0y0z1) * xf;
            let x0y1z1 = read_wave(x0, y1, z1, r1, pi, pf);
            let x1y1z1 = read_wave(x1, y1, z1, r1, pi, pf);
            let xy1z1 = x0y1z1 + (x1y1z1 - x0y1z1) * xf;
            let xyz1 = xy0z1 + (xy1z1 - xy0z1) * yf;
            let mut mix = xyz0 + (xyz1 - xyz0) * zf;
            mix = self.diff_out.process(cutoff, mix) * gain;
            out[i] = mix;
            aux[i] = f2i32(mix * 32.0) as f32 / 32.0;
        }
        xm.done(&mut self.previous_x);
        ym.done(&mut self.previous_y);
        zm.done(&mut self.previous_z);
        fm.done(&mut self.previous_f0);
    }
}
