// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/LanczosResampler.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team; GPL-3.0-or-later, also offered under MIT terms upstream).
//! The kernel tables are per-instance here (upstream they are per-template statics) and the
//! resampler can be re-targeted without allocating via [`LanczosResampler::reset`].
//! TODO(dedupe): move to core::bb.
use super::ops::sum_ps_to_ss;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

const A: usize = 4;
const BUFFER_SZ: usize = 4096;
const FILTER_WIDTH: usize = A * 2;
const TABLE_OBS: usize = 8192;
const DX: f64 = 1.0 / TABLE_OBS as f64;

pub struct LanczosResampler {
    table: Vec<[f32; FILTER_WIDTH]>,
    table_dx: Vec<[f32; FILTER_WIDTH]>,
    input: [Vec<f32>; 2],
    wp: usize,
    sri: f32,
    sro: f32,
    phase_i: f64,
    phase_o: f64,
    d_phase_i: f64,
    d_phase_o: f64,
}

fn kernel(x: f64) -> f64 {
    if x.abs() < 1e-7 {
        return 1.0;
    }
    A as f64 * (PI * x).sin() * (PI * x / A as f64).sin() / (PI * PI * x * x)
}

impl LanczosResampler {
    pub fn new(input_rate: f32, output_rate: f32) -> Self {
        let mut table = vec![[0.0f32; FILTER_WIDTH]; TABLE_OBS + 1];
        let mut table_dx = vec![[0.0f32; FILTER_WIDTH]; TABLE_OBS + 1];
        for t in 0..TABLE_OBS + 1 {
            let x0 = DX * t as f64;
            for i in 0..FILTER_WIDTH {
                let x = x0 + i as f64 - A as f64;
                table[t][i] = kernel(x) as f32;
            }
        }
        for t in 0..TABLE_OBS {
            for i in 0..FILTER_WIDTH {
                table_dx[t][i] = table[t + 1][i] - table[t][i];
            }
        }
        for i in 0..FILTER_WIDTH {
            table_dx[TABLE_OBS][i] = table_dx[0][i];
        }
        let mut r = LanczosResampler {
            table,
            table_dx,
            input: [vec![0.0; BUFFER_SZ * 2], vec![0.0; BUFFER_SZ * 2]],
            wp: 0,
            sri: input_rate,
            sro: output_rate,
            phase_i: 0.0,
            phase_o: 0.0,
            d_phase_i: 1.0,
            d_phase_o: 1.0,
        };
        r.reset(input_rate, output_rate);
        r
    }

    /// Equivalent to constructing a fresh resampler (`make_unique<resamp_t>(in, out)`).
    pub fn reset(&mut self, input_rate: f32, output_rate: f32) {
        self.sri = input_rate;
        self.sro = output_rate;
        self.phase_i = 0.0;
        self.phase_o = 0.0;
        self.d_phase_i = 1.0;
        self.d_phase_o = (self.sri / self.sro) as f64;
        self.input[0].iter_mut().for_each(|x| *x = 0.0);
        self.input[1].iter_mut().for_each(|x| *x = 0.0);
        self.wp = 0;
    }

    #[inline]
    pub fn push(&mut self, l: f32, r: f32) {
        self.input[0][self.wp] = l;
        self.input[0][self.wp + BUFFER_SZ] = l;
        self.input[1][self.wp] = r;
        self.input[1][self.wp + BUFFER_SZ] = r;
        self.wp = (self.wp + 1) & (BUFFER_SZ - 1);
        self.phase_i += self.d_phase_i;
    }

    #[inline]
    fn read(&self, x_back: f64) -> (f32, f32) {
        let p0 = self.wp as f64 - x_back;
        let mut idx0 = p0.floor() as i32;
        let off0 = 1.0 - (p0 - idx0 as f64);
        idx0 = (idx0 + BUFFER_SZ as i32) & (BUFFER_SZ as i32 - 1);
        idx0 += (idx0 <= A as i32) as i32 * BUFFER_SZ as i32;
        let idx0 = idx0 as usize;
        let off0byto = off0 * TABLE_OBS as f64;
        let tidx = off0byto as i32 as usize;
        let fidx = (off0byto - tidx as f64) as f32;
        let mut f = [0.0f32; 8];
        for i in 0..8 {
            f[i] = self.table[tidx][i] + self.table_dx[tidx][i] * fidx;
        }
        let mut out = [0.0f32; 2];
        for (c, o) in out.iter_mut().enumerate() {
            let inp = &self.input[c];
            let mut rv = [0.0f32; 4];
            for l in 0..4 {
                rv[l] = f[l] * inp[idx0 - A + l] + f[4 + l] * inp[idx0 + l];
            }
            *o = sum_ps_to_ss(rv);
        }
        (out[0], out[1])
    }

    pub fn populate_next(&mut self, f_l: &mut [f32], f_r: &mut [f32], max: usize) -> usize {
        let mut populated = 0;
        while populated < max && (self.phase_i - self.phase_o) > (A + 1) as f64 {
            let (l, r) = self.read(self.phase_i - self.phase_o);
            f_l[populated] = l;
            f_r[populated] = r;
            self.phase_o += self.d_phase_o;
            populated += 1;
        }
        populated
    }
}
