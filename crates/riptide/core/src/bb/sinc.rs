// SPDX-License-Identifier: GPL-3.0-or-later
//! Windowed-sinc tables: port of sst-basic-blocks `tables/SincTableProvider.h`
//! (`SurgeSincTableProvider`) and the window/sinc helpers of `dsp/SpecialFunctions.h`.
use alloc::boxed::Box;
#[allow(unused_imports)]
use crate::util::*;

pub const FIRIPOL_M: usize = 256;
pub const FIRIPOL_N: usize = 12;
pub const FIRIPOL_I16_N: usize = 8;

/// sst `sincf`: normalised sinc, sin(pi x)/(pi x).
pub fn sincf(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    (core::f64::consts::PI * x).sin() / (core::f64::consts::PI * x)
}
/// sst `sinc` (unnormalised).
pub fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-22 {
        return 1.0;
    }
    x.sin() / x
}
pub fn symmetric_blackman(i: f64, n: i32) -> f64 {
    let i = i - (n / 2) as f64;
    let n = n as f64;
    0.42 - 0.5 * (2.0 * core::f64::consts::PI * i / n).cos() + 0.08 * (4.0 * core::f64::consts::PI * i / n).cos()
}
pub fn blackman(i: f64, n: i32) -> f64 {
    let n = n as f64;
    0.42 - 0.5 * (2.0 * core::f64::consts::PI * i / (n - 1.0)).cos() + 0.08 * (4.0 * core::f64::consts::PI * i / (n - 1.0)).cos()
}

/// Surge's sinc tables. Layout identical to C++: `sinctable[j*FIRipol_N*2 + i]` holds the
/// tap, `sinctable[j*FIRipol_N*2 + FIRipol_N + i]` the per-1/65536 delta to the next row.
pub struct SurgeSincTables {
    pub sinctable: [f32; (FIRIPOL_M + 1) * FIRIPOL_N * 2],
    pub sinctable1x: [f32; (FIRIPOL_M + 1) * FIRIPOL_N],
    pub sinctable_i16: [i16; (FIRIPOL_M + 1) * FIRIPOL_I16_N],
}

impl SurgeSincTables {
    pub fn new_boxed() -> Box<Self> {
        let mut t = Box::new(SurgeSincTables {
            sinctable: [0.0; (FIRIPOL_M + 1) * FIRIPOL_N * 2],
            sinctable1x: [0.0; (FIRIPOL_M + 1) * FIRIPOL_N],
            sinctable_i16: [0; (FIRIPOL_M + 1) * FIRIPOL_I16_N],
        });
        let cutoff = 0.455f32 as f64;
        let cutoff1x = 0.85f32 as f64;
        let cutoff_i16 = 1.0f64;
        for j in 0..FIRIPOL_M + 1 {
            for i in 0..FIRIPOL_N {
                let t0 = -(i as f64) + (FIRIPOL_N as f64 / 2.0) + j as f64 / FIRIPOL_M as f64 - 1.0;
                let val = (symmetric_blackman(t0, FIRIPOL_N as i32) * cutoff * sincf(cutoff * t0)) as f32;
                let val1x = (symmetric_blackman(t0, FIRIPOL_N as i32) * cutoff1x * sincf(cutoff1x * t0)) as f32;
                t.sinctable[j * FIRIPOL_N * 2 + i] = val;
                t.sinctable1x[j * FIRIPOL_N + i] = val1x;
            }
        }
        for j in 0..FIRIPOL_M {
            for i in 0..FIRIPOL_N {
                t.sinctable[j * FIRIPOL_N * 2 + FIRIPOL_N + i] =
                    ((t.sinctable[(j + 1) * FIRIPOL_N * 2 + i] - t.sinctable[j * FIRIPOL_N * 2 + i]) as f64 / 65536.0) as f32;
            }
        }
        for j in 0..FIRIPOL_M + 1 {
            for i in 0..FIRIPOL_I16_N {
                let t0 = -(i as f64) + (FIRIPOL_I16_N as f64 / 2.0) + j as f64 / FIRIPOL_M as f64 - 1.0;
                let val = (symmetric_blackman(t0, FIRIPOL_I16_N as i32) * cutoff_i16 * sincf(cutoff_i16 * t0)) as f32;
                t.sinctable_i16[j * FIRIPOL_I16_N + i] = (val * 16384.0) as i16;
            }
        }
        t
    }
}
