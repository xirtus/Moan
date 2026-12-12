// SPDX-License-Identifier: GPL-3.0-or-later
//! Allocation-free port of sst-basic-blocks `sst/basic-blocks/dsp/LanczosResampler.h`
//! (Copyright 2023 Paul Walker and the Surge Synth Team / various authors; upstream marks the
//! header GPL-3.0 or MIT, this port is GPL-3.0-or-later).
//!
//! Identical arithmetic to core's `bb::lanczos_resampler` (scalar version of the SSE code,
//! with the same `(x0 + x2) + (x1 + x3)` horizontal sum), but the input ring lives inline in
//! the struct and the kernel tables are a static initialised once without allocating.
//!
//! TODO(dedupe): move to core::bb.
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use core::cell::UnsafeCell;
use core::f64::consts::PI;
use core::sync::atomic::{AtomicU8, Ordering};

pub const A: usize = 4;
pub const BUFFER_SZ: usize = 4096;
pub const FILTER_WIDTH: usize = A * 2;
pub const TABLE_OBS: usize = 8192;
pub const DX: f64 = 1.0 / (TABLE_OBS as f64);

#[inline]
fn kernel(x: f64) -> f64 {
    if x.abs() < 1e-7 {
        return 1.0;
    }
    A as f64 * (PI * x).sin() * (PI * x / A as f64).sin() / (PI * PI * x * x)
}

struct Tables {
    table: UnsafeCell<[[f32; FILTER_WIDTH]; TABLE_OBS + 1]>,
    table_dx: UnsafeCell<[[f32; FILTER_WIDTH]; TABLE_OBS + 1]>,
}

// SAFETY: written exactly once (guarded by `STATE`) before any shared read.
unsafe impl Sync for Tables {}

static TABLES: Tables = Tables {
    table: UnsafeCell::new([[0.0; FILTER_WIDTH]; TABLE_OBS + 1]),
    table_dx: UnsafeCell::new([[0.0; FILTER_WIDTH]; TABLE_OBS + 1]),
};
/// 0 = empty, 1 = being filled, 2 = ready.
static STATE: AtomicU8 = AtomicU8::new(0);

/// `LanczosResampler::lanczosTable` / `lanczosTableDX`, built on first use (no allocation).
#[allow(clippy::type_complexity)]
fn tables() -> (
    &'static [[f32; FILTER_WIDTH]; TABLE_OBS + 1],
    &'static [[f32; FILTER_WIDTH]; TABLE_OBS + 1],
) {
    if STATE.load(Ordering::Acquire) != 2 {
        if STATE
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Acquire)
            .is_ok()
        {
            // SAFETY: we hold the init "lock"; nobody reads before STATE == 2.
            let (t, d) = unsafe { (&mut *TABLES.table.get(), &mut *TABLES.table_dx.get()) };
            for (ti, row) in t.iter_mut().enumerate() {
                let x0 = DX * ti as f64;
                for (i, v) in row.iter_mut().enumerate() {
                    let x = x0 + i as f64 - A as f64;
                    *v = kernel(x) as f32;
                }
            }
            for ti in 0..TABLE_OBS {
                for i in 0..FILTER_WIDTH {
                    // t+1 is fine here since the input goes up to tableObs + 1 size
                    d[ti][i] = t[ti + 1][i] - t[ti][i];
                }
            }
            for i in 0..FILTER_WIDTH {
                // Wrap at the end - deriv is the same
                d[TABLE_OBS][i] = d[0][i];
            }
            STATE.store(2, Ordering::Release);
        } else {
            while STATE.load(Ordering::Acquire) != 2 {
                core::hint::spin_loop();
            }
        }
    }
    // SAFETY: initialised and never written again.
    unsafe { (&*TABLES.table.get(), &*TABLES.table_dx.get()) }
}

/// Warm the kernel tables (call off the audio thread to avoid the one-time build there).
pub fn init_tables() {
    let _ = tables();
}

/// `LanczosResampler<BLOCK_SIZE>`: stereo Lanczos (a = 4) resampler.
#[derive(Clone)]
pub struct LanczosResampler<const BLOCK_SIZE: usize> {
    input: [[f32; BUFFER_SZ * 2]; 2],
    wp: i32,
    pub sri: f32,
    pub sro: f32,
    pub phase_i: f64,
    pub phase_o: f64,
    pub d_phase_i: f64,
    pub d_phase_o: f64,
}

impl<const BLOCK_SIZE: usize> LanczosResampler<BLOCK_SIZE> {
    pub fn new(input_rate: f32, output_rate: f32) -> Self {
        let mut r = LanczosResampler {
            input: [[0.0; BUFFER_SZ * 2]; 2],
            wp: 0,
            sri: 0.0,
            sro: 0.0,
            phase_i: 0.0,
            phase_o: 0.0,
            d_phase_i: 1.0,
            d_phase_o: 1.0,
        };
        r.reset(input_rate, output_rate);
        r
    }

    /// Re-run the constructor in place (Surge placement-news a fresh resampler in `init`).
    pub fn reset(&mut self, input_rate: f32, output_rate: f32) {
        self.input = [[0.0; BUFFER_SZ * 2]; 2];
        self.wp = 0;
        self.sri = input_rate;
        self.sro = output_rate;
        self.phase_i = 0.0;
        self.phase_o = 0.0;
        self.d_phase_i = 1.0;
        self.d_phase_o = (input_rate / output_rate) as f64;
        let _ = tables();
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
    pub fn read(&self, x_back: f64) -> (f32, f32) {
        let (table, table_dx) = tables();
        let p0 = self.wp as f64 - x_back;
        let mut idx0 = p0.floor() as i32;
        let off0 = 1.0 - (p0 - idx0 as f64);

        idx0 = (idx0 + BUFFER_SZ as i32) & (BUFFER_SZ as i32 - 1);
        idx0 += (idx0 <= A as i32) as i32 * BUFFER_SZ as i32;

        let off0byto = off0 * TABLE_OBS as f64;
        let tidx = off0byto as i32 as usize;
        let fidx = off0byto - tidx as f64;

        let fl = fidx as f32;
        let t = &table[tidx];
        let dt = &table_dx[tidx];
        let mut f0 = [0.0f32; 4];
        let mut f1 = [0.0f32; 4];
        for j in 0..4 {
            f0[j] = t[j] + dt[j] * fl;
            f1[j] = t[4 + j] + dt[4 + j] * fl;
        }

        let i = idx0 as usize;
        let mut out = [0.0f32; 2];
        for (c, o) in out.iter_mut().enumerate() {
            let inp = &self.input[c];
            let mut rv = [0.0f32; 4];
            for j in 0..4 {
                rv[j] = f0[j] * inp[i - A + j] + f1[j] * inp[i + j];
            }
            *o = (rv[0] + rv[2]) + (rv[1] + rv[3]);
        }
        (out[0], out[1])
    }

    #[inline]
    pub fn inputs_required_to_generate_outputs(&self, desired_outputs: usize) -> usize {
        let res = (A + 1) as f64
            - (self.phase_i - self.phase_o - self.d_phase_o * desired_outputs as f64);
        (res + 1.0).max(0.0) as usize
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

    /// Populates `BLOCK_SIZE << 1` items (assumes the caller checked the range).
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
    pub fn renormalize_phases(&mut self) {
        self.phase_i -= self.phase_o;
        self.phase_o = 0.0;
    }
}
