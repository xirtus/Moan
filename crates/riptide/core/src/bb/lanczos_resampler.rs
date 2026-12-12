// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `sst/basic-blocks/dsp/LanczosResampler.h` (Copyright 2023 Paul
//! Walker and the Surge Synth Team / various authors). Upstream marks this header as usable
//! under GPL-3.0 or MIT; this port is GPL-3.0-or-later.
//!
//! See <https://en.wikipedia.org/wiki/Lanczos_resampling>. The upstream static kernel tables are
//! one process-wide lazily built table set here (they do not depend on the block size).

use crate::bb::fast_math::F32x4;
#[allow(unused_imports)]
use crate::util::*;
use alloc::boxed::Box;
use core::f64::consts::PI as M_PI;
use symp_dsp::no_std_math::OnceCell;

pub const A: usize = 4;
pub const BUFFER_SZ: usize = 4096;
pub const FILTER_WIDTH: usize = A * 2;
pub const TABLE_OBS: usize = 8192;
pub const DX: f64 = 1.0 / (TABLE_OBS as f64);

pub struct LanczosTables {
    pub lanczos_table: [[f32; FILTER_WIDTH]; TABLE_OBS + 1],
    pub lanczos_table_dx: [[f32; FILTER_WIDTH]; TABLE_OBS + 1],
}

#[inline]
fn kernel(x: f64) -> f64 {
    if x.abs() < 1e-7 {
        return 1.0;
    }
    A as f64 * (M_PI * x).sin() * (M_PI * x / A as f64).sin() / (M_PI * M_PI * x * x)
}

static TABLES: OnceCell<Box<LanczosTables>> = OnceCell::new();

/// The shared kernel tables (built on first use).
pub fn lanczos_tables() -> &'static LanczosTables {
    TABLES.get_or_init(|| {
        let mut t = Box::new(LanczosTables {
            lanczos_table: [[0.0; FILTER_WIDTH]; TABLE_OBS + 1],
            lanczos_table_dx: [[0.0; FILTER_WIDTH]; TABLE_OBS + 1],
        });
        for ti in 0..TABLE_OBS + 1 {
            let x0 = DX * ti as f64;
            for i in 0..FILTER_WIDTH {
                let x = x0 + i as f64 - A as f64;
                t.lanczos_table[ti][i] = kernel(x) as f32;
            }
        }
        for ti in 0..TABLE_OBS {
            for i in 0..FILTER_WIDTH {
                // t+1 is fine here since the input goes up to tableObs + 1 size
                t.lanczos_table_dx[ti][i] = t.lanczos_table[ti + 1][i] - t.lanczos_table[ti][i];
            }
        }
        for i in 0..FILTER_WIDTH {
            // Wrap at the end - deriv is the same
            t.lanczos_table_dx[TABLE_OBS][i] = t.lanczos_table_dx[0][i];
        }
        t
    })
}

/// `mechanics::sum_ps_to_float`: (x0 + x2) + (x1 + x3).
#[inline(always)]
fn sum_ps_to_float(x: F32x4) -> f32 {
    let a0 = x[0] + x[2];
    let a1 = x[1] + x[3];
    a0 + a1
}

/// Stereo Lanczos (a = 4) resampler.
pub struct LanczosResampler<const BLOCK_SIZE: usize> {
    pub input: Box<[[f32; BUFFER_SZ * 2]; 2]>,
    pub wp: i32,
    pub sri: f32,
    pub sro: f32,
    pub phase_i: f64,
    pub phase_o: f64,
    pub d_phase_i: f64,
    pub d_phase_o: f64,
    tables: &'static LanczosTables,
}

impl<const BLOCK_SIZE: usize> LanczosResampler<BLOCK_SIZE> {
    pub const A: usize = A;
    pub const BUFFER_SZ: usize = BUFFER_SZ;
    pub const FILTER_WIDTH: usize = FILTER_WIDTH;
    pub const TABLE_OBS: usize = TABLE_OBS;

    pub fn new(input_rate: f32, output_rate: f32) -> Self {
        Self {
            input: Box::new([[0.0; BUFFER_SZ * 2]; 2]),
            wp: 0,
            sri: input_rate,
            sro: output_rate,
            phase_i: 0.0,
            phase_o: 0.0,
            d_phase_i: 1.0,
            d_phase_o: (input_rate / output_rate) as f64,
            tables: lanczos_tables(),
        }
    }

    #[inline]
    pub fn kernel(&self, x: f64) -> f64 {
        kernel(x)
    }

    #[inline]
    pub fn push(&mut self, f_l: f32, f_r: f32) {
        let wp = self.wp as usize;
        self.input[0][wp] = f_l;
        self.input[0][wp + BUFFER_SZ] = f_l; // this way we can always wrap
        self.input[1][wp] = f_r;
        self.input[1][wp + BUFFER_SZ] = f_r;
        self.wp = (self.wp + 1) & (BUFFER_SZ as i32 - 1);
        self.phase_i += self.d_phase_i;
    }

    #[inline]
    pub fn read_zoh(&self, x_back: f64) -> (f32, f32) {
        let p0 = self.wp as f64 - x_back;
        let mut idx0 = p0 as i32;
        idx0 = (idx0 + BUFFER_SZ as i32) & (BUFFER_SZ as i32 - 1);
        if idx0 <= A as i32 {
            idx0 += BUFFER_SZ as i32;
        }
        let i = idx0 as usize;
        (self.input[0][i], self.input[1][i])
    }

    #[inline]
    pub fn read_lin(&self, x_back: f64) -> (f32, f32) {
        let p0 = self.wp as f64 - x_back;
        let mut idx0 = p0 as i32;
        let frac = (p0 - idx0 as f64) as f32;
        idx0 = (idx0 + BUFFER_SZ as i32) & (BUFFER_SZ as i32 - 1);
        if idx0 <= A as i32 {
            idx0 += BUFFER_SZ as i32;
        }
        let i = idx0 as usize;
        let fr = frac as f64;
        let l = (1.0 - fr) * self.input[0][i] as f64 + fr * self.input[0][i + 1] as f64;
        let r = (1.0 - fr) * self.input[1][i] as f64 + fr * self.input[1][i + 1] as f64;
        (l as f32, r as f32)
    }

    #[inline]
    pub fn read(&self, x_back: f64) -> (f32, f32) {
        let p0 = self.wp as f64 - x_back;
        let mut idx0 = p0.floor() as i32;
        let off0 = 1.0 - (p0 - idx0 as f64);

        idx0 = (idx0 + BUFFER_SZ as i32) & (BUFFER_SZ as i32 - 1);
        idx0 += (idx0 <= A as i32) as i32 * BUFFER_SZ as i32;

        let off0byto = off0 * TABLE_OBS as f64;
        let tidx = off0byto as i32 as usize;
        let fidx = off0byto - tidx as f64;

        let fl = fidx as f32;
        let t = &self.tables.lanczos_table[tidx];
        let dt = &self.tables.lanczos_table_dx[tidx];
        let mut f0 = [0.0f32; 4];
        let mut f1 = [0.0f32; 4];
        for j in 0..4 {
            f0[j] = t[j] + dt[j] * fl;
            f1[j] = t[4 + j] + dt[4 + j] * fl;
        }

        let i = idx0 as usize;
        let mut out = [0.0f32; 2];
        for c in 0..2 {
            let inp = &self.input[c];
            let mut rv = [0.0f32; 4];
            for j in 0..4 {
                rv[j] = f0[j] * inp[i - A + j] + f1[j] * inp[i + j];
            }
            out[c] = sum_ps_to_float(rv);
        }
        (out[0], out[1])
    }

    #[inline]
    pub fn inputs_required_to_generate_outputs(&self, desired_outputs: usize) -> usize {
        /*
         * So (phaseI + dPhaseI * res - phaseO - dPhaseO * desiredOutputs) * sri > A + 1
         *
         * Use the fact that dPhaseI = sri and find
         * res > (A+1) - (phaseI - phaseO + dPhaseO * desiredOutputs) * sri
         */
        let res = (A + 1) as f64
            - (self.phase_i - self.phase_o - self.d_phase_o * desired_outputs as f64);
        (res + 1.0).max(0.0) as usize // Check this calculation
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

    /// Dangerous but efficient: populates `BLOCK_SIZE` items, assuming you have checked the
    /// range.
    pub fn populate_next_block_size(&mut self, f_l: &mut [f32], f_r: &mut [f32]) {
        let r0 = self.phase_i - self.phase_o;
        for i in 0..BLOCK_SIZE {
            let (l, r) = self.read(r0 - i as f64 * self.d_phase_o);
            f_l[i] = l;
            f_r[i] = r;
        }
        self.phase_o += BLOCK_SIZE as f64 * self.d_phase_o;
    }

    pub fn populate_next_block_size_lin(&mut self, f_l: &mut [f32], f_r: &mut [f32]) {
        let r0 = self.phase_i - self.phase_o;
        for i in 0..BLOCK_SIZE {
            let (l, r) = self.read_lin(r0 - i as f64 * self.d_phase_o);
            f_l[i] = l;
            f_r[i] = r;
        }
        self.phase_o += BLOCK_SIZE as f64 * self.d_phase_o;
    }

    pub fn populate_next_block_size_zoh(&mut self, f_l: &mut [f32], f_r: &mut [f32]) {
        let r0 = self.phase_i - self.phase_o;
        for i in 0..BLOCK_SIZE {
            let (l, r) = self.read_zoh(r0 - i as f64 * self.d_phase_o);
            f_l[i] = l;
            f_r[i] = r;
        }
        self.phase_o += BLOCK_SIZE as f64 * self.d_phase_o;
    }

    /// Populates `BLOCK_SIZE << 1` items.
    pub fn populate_next_block_size_os(&mut self, f_l: &mut [f32], f_r: &mut [f32]) {
        let r0 = self.phase_i - self.phase_o;
        for i in 0..BLOCK_SIZE << 1 {
            let (l, r) = self.read(r0 - i as f64 * self.d_phase_o);
            f_l[i] = l;
            f_r[i] = r;
        }
        self.phase_o += (BLOCK_SIZE << 1) as f64 * self.d_phase_o;
    }

    #[inline]
    pub fn advance_read_pointer(&mut self, n: usize) {
        self.phase_o += n as f64 * self.d_phase_o;
    }

    #[inline]
    pub fn snap_out_to_in(&mut self) {
        self.phase_o = 0.0;
        self.phase_i = 0.0;
    }

    #[inline]
    pub fn renormalize_phases(&mut self) {
        self.phase_i -= self.phase_o;
        self.phase_o = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    #[test]
    fn passes_low_sine_44_to_48() {
        let mut r = LanczosResampler::<32>::new(44100.0, 48000.0);
        let f = 440.0f64;
        let mut n_in = 0usize;
        let mut outs: Vec<f32> = Vec::new();
        let mut bl = [0.0f32; 64];
        let mut br = [0.0f32; 64];
        while outs.len() < 20000 {
            let need = r.inputs_required_to_generate_outputs(32);
            for _ in 0..need {
                let x = (2.0 * core::f64::consts::PI * f * n_in as f64 / 44100.0).sin() as f32;
                r.push(x, -x);
                n_in += 1;
            }
            r.populate_next_block_size(&mut bl, &mut br);
            for i in 0..32 {
                assert!(bl[i].is_finite() && (bl[i] + br[i]).abs() < 1e-6);
                outs.push(bl[i]);
            }
            r.renormalize_phases();
        }
        // amplitude ~1 and frequency 440Hz at 48k: count zero crossings
        let tail = &outs[2000..];
        let peak = tail.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
        assert!((peak - 1.0).abs() < 0.01, "peak {peak}");
        let zc = tail
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        let expect = f * tail.len() as f64 / 48000.0;
        assert!((zc as f64 - expect).abs() <= 1.5, "zc {zc} vs {expect}");
    }

    #[test]
    fn populate_next_and_variants() {
        let mut r = LanczosResampler::<32>::new(48000.0, 96000.0);
        for i in 0..200 {
            let x = (i as f32 * 0.05).sin();
            r.push(x, x);
        }
        let mut l = [0.0f32; 512];
        let mut rr = [0.0f32; 512];
        let n = r.populate_next(&mut l, &mut rr, 512);
        assert!(n > 300 && n < 400, "{n}");
        assert!(l[..n].iter().all(|x| x.is_finite() && x.abs() < 1.1));
        let mut r2 = LanczosResampler::<32>::new(48000.0, 48000.0);
        for i in 0..100 {
            r2.push(i as f32, i as f32);
        }
        let (zl, _) = r2.read_zoh(10.0);
        let (ll, _) = r2.read_lin(10.5);
        let (sl, _) = r2.read(10.0);
        assert!(zl.is_finite() && ll.is_finite() && sl.is_finite());
    }
}
