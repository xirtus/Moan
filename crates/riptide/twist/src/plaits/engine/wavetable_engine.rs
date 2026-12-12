// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/wavetable_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). 8x8x3 wave terrain.
use super::Engine;
use crate::plaits::oscillator::wavetable_oscillator::{interpolate_wave_hermite, Differentiator};
use crate::plaits::resources::WAV_INTEGRATED_WAVES;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters, A0};

#[derive(Clone, Copy, Default)]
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

#[inline(always)]
fn clamp(x: f32, amount: f32) -> f32 {
    let x = constrain((x - 0.5) * amount, -0.5, 0.5);
    x + 0.5
}

const TABLE_SIZE: usize = 256;
const TABLE_SIZE_F: f32 = TABLE_SIZE as f32;

#[inline(always)]
fn read_wave(
    x: i32,
    y: i32,
    z: i32,
    randomize: i32,
    phase_integral: i32,
    phase_fractional: f32,
) -> f32 {
    let wave = ((x + y * 8 + z * 64) * randomize) % 192;
    let start = wave as usize * (TABLE_SIZE + 4);
    interpolate_wave_hermite(
        &WAV_INTEGRATED_WAVES[start..start + TABLE_SIZE + 4],
        phase_integral,
        phase_fractional,
    )
}

impl Engine for WavetableEngine {
    fn init(&mut self, _allocator: &mut BufferAllocator, _ram: RamPtr) {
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
        let f0 = note_to_frequency(p.note);

        one_pole(&mut self.x_pre_lp, p.timbre * 6.9999, 0.2);
        one_pole(&mut self.y_pre_lp, p.morph * 6.9999, 0.2);
        one_pole(&mut self.z_pre_lp, p.harmonics * 6.9999, 0.05);

        let x = self.x_pre_lp;
        let y = self.y_pre_lp;
        let z = self.z_pre_lp;

        let quantization = (z - 3.0).max(0.0).min(1.0);
        let lp_coefficient = (2.0 * f0 * (4.0 - 3.0 * quantization)).max(0.01).min(0.1);

        let (x_integral, mut x_fractional) = integral_fractional(x);
        let (y_integral, mut y_fractional) = integral_fractional(y);
        let (z_integral, mut z_fractional) = integral_fractional(z);

        x_fractional += quantization * (clamp(x_fractional, 16.0) - x_fractional);
        y_fractional += quantization * (clamp(y_fractional, 16.0) - y_fractional);
        z_fractional += quantization * (clamp(z_fractional, 16.0) - z_fractional);

        let mut x_modulation =
            ParameterInterpolator::new(self.previous_x, x_integral as f32 + x_fractional, size);
        let mut y_modulation =
            ParameterInterpolator::new(self.previous_y, y_integral as f32 + y_fractional, size);
        let mut z_modulation =
            ParameterInterpolator::new(self.previous_z, z_integral as f32 + z_fractional, size);
        let mut f0_modulation = ParameterInterpolator::new(self.previous_f0, f0, size);

        for (o, a) in out.iter_mut().zip(aux.iter_mut()) {
            let f0 = f0_modulation.next();

            let gain = (1.0 / (f0 * 131072.0)) * (0.95 - f0);
            let cutoff = (TABLE_SIZE_F * f0).min(1.0);

            one_pole(&mut self.x_lp, x_modulation.next(), lp_coefficient);
            one_pole(&mut self.y_lp, y_modulation.next(), lp_coefficient);
            one_pole(&mut self.z_lp, z_modulation.next(), lp_coefficient);

            let (x_integral, x_fractional) = integral_fractional(self.x_lp);
            let (y_integral, y_fractional) = integral_fractional(self.y_lp);
            let (z_integral, z_fractional) = integral_fractional(self.z_lp);

            self.phase += f0;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }

            let (p_integral, p_fractional) = integral_fractional(self.phase * TABLE_SIZE_F);

            let x0 = x_integral;
            let x1 = x_integral + 1;
            let y0 = y_integral;
            let y1 = y_integral + 1;
            let mut z0 = z_integral;
            let mut z1 = z_integral + 1;

            if z0 >= 4 {
                z0 = 7 - z0;
            }
            if z1 >= 4 {
                z1 = 7 - z1;
            }

            let r0 = if z0 == 3 { 101 } else { 1 };
            let r1 = if z1 == 3 { 101 } else { 1 };

            let x0y0z0 = read_wave(x0, y0, z0, r0, p_integral, p_fractional);
            let x1y0z0 = read_wave(x1, y0, z0, r0, p_integral, p_fractional);
            let xy0z0 = x0y0z0 + (x1y0z0 - x0y0z0) * x_fractional;

            let x0y1z0 = read_wave(x0, y1, z0, r0, p_integral, p_fractional);
            let x1y1z0 = read_wave(x1, y1, z0, r0, p_integral, p_fractional);
            let xy1z0 = x0y1z0 + (x1y1z0 - x0y1z0) * x_fractional;

            let xyz0 = xy0z0 + (xy1z0 - xy0z0) * y_fractional;

            let x0y0z1 = read_wave(x0, y0, z1, r1, p_integral, p_fractional);
            let x1y0z1 = read_wave(x1, y0, z1, r1, p_integral, p_fractional);
            let xy0z1 = x0y0z1 + (x1y0z1 - x0y0z1) * x_fractional;

            let x0y1z1 = read_wave(x0, y1, z1, r1, p_integral, p_fractional);
            let x1y1z1 = read_wave(x1, y1, z1, r1, p_integral, p_fractional);
            let xy1z1 = x0y1z1 + (x1y1z1 - x0y1z1) * x_fractional;

            let xyz1 = xy0z1 + (xy1z1 - xy0z1) * y_fractional;

            let mut mix = xyz0 + (xyz1 - xyz0) * z_fractional;
            mix = self.diff_out.process(cutoff, mix) * gain;
            *o = mix;
            *a = ((mix * 32.0) as i32) as f32 / 32.0;
        }
        self.previous_x = x_modulation.value;
        self.previous_y = y_modulation.value;
        self.previous_z = z_modulation.value;
        self.previous_f0 = f0_modulation.value;
    }
}
