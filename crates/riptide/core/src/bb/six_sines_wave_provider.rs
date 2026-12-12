// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `tables/SixSinesWaveProvider.h` (Copyright 2019-2026 Paul Walker and
//! the Surge Synth Team, GPL-3.0-or-later).
//!
//! This class is taken from the Six Sines synthesizer whose code is found at
//! https://github.com/baconpaul/six-sines . The Six Sines source code was released under the
//! MIT license, and this simplified file can be used in an MIT context as well.
//!
//! The upstream `inline static` tables live in a process-wide lazily-initialised
//! [`SixSinesStatics`]; like upstream, the first initialisation decides whether all waveforms
//! or only the sine are built (`butOnlyForSine`). Only the waveforms built are allocated.
use crate::bb::fast_math::F32x4;
#[allow(unused_imports)]
use crate::util::*;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI as M_PI;
use symp_dsp::no_std_math::OnceCell;

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveForm {
    /// these stream so you know....
    Sin = 0,
    SinFifth,
    Squarish,
    Sawish,
    Triangle,
    SinOfCubed,

    Tx2,
    Tx3,
    Tx4,
    Tx5,
    Tx6,
    Tx7,
    Tx8,

    SpikyTx2,
    SpikyTx4,
    SpikyTx6,
    SpikyTx8,

    HannWindow,
    BlackmanHarrisWindow,
    HalfBlackmanHarrisWindow,
    TukeyWindow,
}

pub const NUM_WAVEFORMS: usize = 21;
pub const N_POINTS: usize = 1 << 12;
pub const N_QUADRANTS: usize = 4;
const NP1: usize = N_POINTS + 1;

/// The upstream static tables. `quadrant_table` / `d_quadrant_table` are indexed
/// `[(wf * N_QUADRANTS + q) * (N_POINTS + 1) + i]`, `simd_full_quad` `[wf * N_QUADRANTS * N_POINTS
/// + q * N_POINTS + i]`; only `n_waveforms` waveforms are stored.
pub struct SixSinesStatics {
    pub x_table: Box<[[f64; NP1]; N_QUADRANTS]>,
    pub quadrant_table: Vec<f32>,
    pub d_quadrant_table: Vec<f32>,
    pub cubic_hermite_coefficients: Box<[[f32; N_POINTS]; N_QUADRANTS]>,
    pub linterp_coefficients: Box<[[f32; N_POINTS]; 2]>,
    /// for each quad it is q, dq, q+1, dq+1
    pub simd_full_quad: Vec<F32x4>,
    /// it is c0, c1, c2, c3
    pub simd_cubic: Vec<F32x4>,
    pub n_waveforms: usize,
    pub but_only_for_sine: bool,
}

static STATICS: OnceCell<SixSinesStatics> = OnceCell::new();

const TWO_PI: f64 = 2.0 * M_PI;

fn box_zeroed<T: Copy, const N: usize, const M: usize>(z: T) -> Box<[[T; N]; M]> {
    let v: Vec<[T; N]> = vec![[z; N]; M];
    let b = v.into_boxed_slice();
    // SAFETY: length is exactly M
    unsafe { Box::from_raw(Box::into_raw(b) as *mut [[T; N]; M]) }
}

impl SixSinesStatics {
    fn fill_table(&mut self, wf: usize, der: impl Fn(f64, usize) -> (f64, f64)) {
        let dxd_phase: f64 = 1.0 / (N_QUADRANTS * (N_POINTS - 1)) as f64;
        for q in 0..N_QUADRANTS {
            for i in 0..NP1 {
                let (v, dvdx) = der(self.x_table[q][i], q);
                let idx = (wf * N_QUADRANTS + q) * NP1 + i;
                self.quadrant_table[idx] = v as f32;
                self.d_quadrant_table[idx] = (dvdx * dxd_phase) as f32;
            }
        }
    }

    fn build(all_waves: bool) -> Self {
        let n_waveforms = if all_waves { NUM_WAVEFORMS } else { 1 };
        let mut s = Self {
            x_table: box_zeroed(0.0f64),
            quadrant_table: vec![0.0; n_waveforms * N_QUADRANTS * NP1],
            d_quadrant_table: vec![0.0; n_waveforms * N_QUADRANTS * NP1],
            cubic_hermite_coefficients: box_zeroed(0.0f32),
            linterp_coefficients: box_zeroed(0.0f32),
            simd_full_quad: vec![[0.0; 4]; n_waveforms * N_QUADRANTS * N_POINTS],
            simd_cubic: vec![[0.0; 4]; N_POINTS],
            n_waveforms,
            but_only_for_sine: !all_waves,
        };

        for i in 0..NP1 {
            for q in 0..N_QUADRANTS {
                s.x_table[q][i] = (1.0 * i as f64 / (N_POINTS - 1) as f64 + q as f64) * 0.25;
            }
        }

        // Waveform 0: sin(2pix);
        s.fill_table(WaveForm::Sin as usize, |x, _q| {
            (F64Ext::sin(TWO_PI * x), TWO_PI * F64Ext::cos(TWO_PI * x))
        });

        if all_waves {
            Self::fill_all(&mut s);
        }

        // Fill up interp buffers
        for i in 0..N_POINTS {
            let t = 1.0f32 * i as f32 / (1 << 12) as f32;

            let c0 = 2.0 * t * t * t - 3.0 * t * t + 1.0;
            let c1 = t * t * t - 2.0 * t * t + t;
            let c2 = -2.0 * t * t * t + 3.0 * t * t;
            let c3 = t * t * t - t * t;

            s.cubic_hermite_coefficients[0][i] = c0;
            s.cubic_hermite_coefficients[1][i] = c1;
            s.cubic_hermite_coefficients[2][i] = c2;
            s.cubic_hermite_coefficients[3][i] = c3;

            s.linterp_coefficients[0][i] = 1.0 - t;
            s.linterp_coefficients[1][i] = t;
        }
        // Load the SIMD buffers
        for i in 0..N_POINTS {
            for wf in 0..n_waveforms {
                for q in 0..4 {
                    let base = (wf * N_QUADRANTS + q) * NP1;
                    s.simd_full_quad[wf * N_QUADRANTS * N_POINTS + N_POINTS * q + i] = [
                        s.quadrant_table[base + i],
                        s.d_quadrant_table[base + i],
                        s.quadrant_table[base + i + 1],
                        s.d_quadrant_table[base + i + 1],
                    ];
                }
            }
            s.simd_cubic[i] = [
                s.cubic_hermite_coefficients[0][i],
                s.cubic_hermite_coefficients[1][i],
                s.cubic_hermite_coefficients[2][i],
                s.cubic_hermite_coefficients[3][i],
            ];
        }
        s
    }

    fn fill_all(s: &mut Self) {
        use WaveForm::*;
        let sin = F64Ext::sin;
        let cos = F64Ext::cos;

        // Waveform 1: sin(2pix)^4. Deriv is 5 2pix sin(2pix)^4 cos(2pix)
        s.fill_table(SinFifth as usize, |x, _q| {
            let sn = sin(TWO_PI * x);
            let c = cos(TWO_PI * x);
            let v = sn * sn * sn * sn * sn;
            let dv = 5.0 * TWO_PI * sn * sn * sn * sn * c;
            (v, dv)
        });

        // Waveform 2: Square-ish with sin 8 transitions
        s.fill_table(Squarish as usize, |x, _q| {
            const WIN_FREQ: f64 = 8.0;
            const D_FR: f64 = 1.0 / (4.0 * WIN_FREQ);
            const TWO_PI_F: f64 = TWO_PI * WIN_FREQ;
            // v, dv are floats upstream
            let (v, dv): (f32, f32);
            if x <= D_FR || x > 1.0 - D_FR {
                v = sin(TWO_PI_F * x) as f32;
                dv = (TWO_PI_F * cos(2.0 * M_PI * 4.0 * x)) as f32;
            } else if x <= 0.5 - D_FR {
                v = 1.0;
                dv = 0.0;
            } else if x < 0.5 + D_FR {
                v = -sin(TWO_PI_F * x) as f32;
                dv = (TWO_PI_F * cos(2.0 * M_PI * WIN_FREQ * x)) as f32;
            } else {
                v = -1.0;
                dv = 0.0;
            }
            (v as f64, dv as f64)
        });

        // Waveform 3: Saw-ish with sin 4 transitions
        // ALl in x < 0 < 1
        // a = 1 - 2 x
        // b = sin 6pi x
        // c = sin(pi (32 (x - 0.5)^6 + 0.5))
        // res = b + c * (a-b)
        // dres = db + dc (a-b) + c (da - db)
        // (upstream computes an unused `co` here)
        s.fill_table(Sawish as usize, |x, _q| {
            let a = 1.0 - 2.0 * x;
            let da = -2.0;

            let b = sin(6.0 * M_PI * x);
            let db = 6.0 * M_PI * cos(6.0 * M_PI * x);

            let c = sin(M_PI * (32.0 * F64Ext::powi(x - 0.5, 6) + 0.5));
            // gross
            let eps = 0.00001;
            let cp = sin(M_PI * (32.0 * F64Ext::powi(x + eps - 0.5, 6) + 0.5));
            let cm = sin(M_PI * (32.0 * F64Ext::powi(x - eps - 0.5, 6) + 0.5));
            let dc = (cp - cm) / 2.0 * eps; // sic: upstream multiplies by eps

            let v = b + c * (a - b);
            let dv = db + dc * (a - b) + c * (da - db);

            // Convert to upward saw
            (-v, -dv)
        });

        s.fill_table(Triangle as usize, |x, q| {
            if q == 0 {
                (4.0 * x, 4.0)
            } else if q == 3 {
                (4.0 * x - 4.0, 4.0)
            } else {
                (2.0 - 4.0 * x, -4.0)
            }
        });
        s.fill_table(SinOfCubed as usize, |x, _q| {
            let z = x * 2.0 - 1.0;
            let dzdx = 2.0;
            let v = sin(TWO_PI * z * z * z);
            let dvdz = 3.0 * TWO_PI * z * z * cos(TWO_PI * z * z * z);
            let dv = dvdz * dzdx;
            // Above is a downward saw and we want upward
            (v, dv)
        });

        s.fill_table(Tx2 as usize, |x, q| {
            if q == 0 || q == 1 {
                (
                    0.5 * (sin(4.0 * M_PI * (x - 0.125)) + 1.0),
                    2.0 * M_PI * cos(4.0 * M_PI * (x - 0.125)),
                )
            } else {
                (
                    -0.5 * (sin(4.0 * M_PI * (x - 0.125)) + 1.0),
                    -2.0 * M_PI * cos(4.0 * M_PI * (x - 0.125)),
                )
            }
        });

        s.fill_table(SpikyTx2 as usize, |x, q| {
            let sn = sin(TWO_PI * x);
            let c = cos(TWO_PI * x);
            match q {
                0 => (1.0 - c, TWO_PI * sn),
                1 => (1.0 + c, -TWO_PI * sn),
                2 => (-1.0 - c, TWO_PI * sn),
                _ => (c - 1.0, -TWO_PI * sn),
            }
        });

        s.fill_table(Tx3 as usize, |x, q| {
            let sn = sin(TWO_PI * x);
            let c = cos(TWO_PI * x);
            match q {
                0 | 1 => (sn, TWO_PI * c),
                _ => (0.0, 0.0),
            }
        });

        s.fill_table(Tx4 as usize, |x, q| {
            if q == 0 || q == 1 {
                (
                    0.5 * (sin(4.0 * M_PI * (x - 0.125)) + 1.0),
                    2.0 * M_PI * cos(4.0 * M_PI * (x - 0.125)),
                )
            } else {
                (0.0, 0.0)
            }
        });

        s.fill_table(SpikyTx4 as usize, |x, q| {
            let sn = sin(TWO_PI * x);
            let c = cos(TWO_PI * x);
            match q {
                0 => (1.0 - c, TWO_PI * sn),
                1 => (1.0 + c, -TWO_PI * sn),
                _ => (0.0, 0.0),
            }
        });

        s.fill_table(Tx5 as usize, |x, q| {
            let sn = sin(2.0 * TWO_PI * x);
            let c = cos(2.0 * TWO_PI * x);
            match q {
                0 | 1 => (sn, 2.0 * TWO_PI * c),
                _ => (0.0, 0.0),
            }
        });

        s.fill_table(Tx6 as usize, |x, q| {
            if q == 0 {
                (
                    0.5 * (sin(8.0 * M_PI * (x - 0.0625)) + 1.0),
                    4.0 * M_PI * cos(8.0 * M_PI * (x - 0.0625)),
                )
            } else if q == 1 {
                (
                    -0.5 * (sin(8.0 * M_PI * (x - 0.0625)) + 1.0),
                    -4.0 * M_PI * cos(8.0 * M_PI * (x - 0.0625)),
                )
            } else {
                (0.0, 0.0)
            }
        });
        s.fill_table(SpikyTx6 as usize, |x, q| {
            let sn = sin(2.0 * TWO_PI * x);
            let c = cos(2.0 * TWO_PI * x);
            let mut oct = q * 2;
            if x > 0.125 && q == 0 {
                oct += 1;
            } else if x > 0.375 && q == 1 {
                oct += 1;
            }
            match oct {
                0 => (1.0 - c, 2.0 * TWO_PI * sn),
                1 => (1.0 + c, -2.0 * TWO_PI * sn),
                2 => (-1.0 - c, 2.0 * TWO_PI * sn),
                3 => (c - 1.0, -2.0 * TWO_PI * sn),
                _ => (0.0, 0.0),
            }
        });

        s.fill_table(Tx7 as usize, |x, q| {
            let sn = sin(2.0 * TWO_PI * x);
            let c = cos(2.0 * TWO_PI * x);
            match q {
                0 => (sn, 2.0 * TWO_PI * c),
                1 => (-sn, -2.0 * TWO_PI * c),
                _ => (0.0, 0.0),
            }
        });

        s.fill_table(Tx8 as usize, |x, q| {
            if q == 0 || q == 1 {
                (
                    0.5 * (sin(8.0 * M_PI * (x - 0.0625)) + 1.0),
                    4.0 * M_PI * cos(8.0 * M_PI * (x - 0.0625)),
                )
            } else {
                (0.0, 0.0)
            }
        });
        s.fill_table(SpikyTx8 as usize, |x, q| {
            let sn = sin(2.0 * TWO_PI * x);
            let c = cos(2.0 * TWO_PI * x);
            let mut oct = q * 2;
            if x > 0.125 && q == 0 {
                oct += 1;
            } else if x > 0.375 && q == 1 {
                oct += 1;
            }
            match oct {
                0 => (1.0 - c, 2.0 * TWO_PI * sn),
                1 => (1.0 + c, -2.0 * TWO_PI * sn),
                2 => (1.0 + c, -2.0 * TWO_PI * sn),
                3 => (-c + 1.0, 2.0 * TWO_PI * sn),
                _ => (0.0, 0.0),
            }
        });

        // Thanks to https://en.wikipedia.org/wiki/Window_function for these
        // HANN: 0.5 * (1-cos 2pix). Derivative is pi sin 2pix
        s.fill_table(HannWindow as usize, |x, _q| {
            (
                0.5 * (1.0 - cos(2.0 * M_PI * x)),
                M_PI * sin(2.0 * M_PI * x),
            )
        });

        let cos_sum = |x: f64, a0: f64, a1: f64, a2: f64, a3: f64, a4: f64| -> (f64, f64) {
            let v = a0 - a1 * cos(TWO_PI * x) + a2 * cos(2.0 * TWO_PI * x)
                - a3 * cos(3.0 * TWO_PI * x)
                + a4 * cos(4.0 * TWO_PI * x);
            let dv = -a1 * TWO_PI * sin(TWO_PI * x) + a2 * 2.0 * TWO_PI * sin(2.0 * TWO_PI * x)
                - a3 * 3.0 * TWO_PI * sin(3.0 * TWO_PI * x)
                + a4 * 4.0 * TWO_PI * sin(4.0 * TWO_PI * x);
            (v, dv)
        };
        s.fill_table(BlackmanHarrisWindow as usize, |x, _q| {
            cos_sum(x, 0.35875, 0.48829, 0.14128, 0.01168, 0.00196)
        });
        s.fill_table(HalfBlackmanHarrisWindow as usize, |x, q| {
            if q == 2 || q == 3 {
                return (0.0, 0.0);
            }
            let res = cos_sum(x * 2.0, 0.35875, 0.48829, 0.14128, 0.01168, 0.00196);
            (res.0, res.1 * 2.0)
        });

        // Tukey with alpha 0.15
        s.fill_table(TukeyWindow as usize, |mut x, q| {
            let alpha = 0.15f32 as f64;
            let mut d_sign = 1.0;
            if q == 2 || q == 3 {
                x = 1.0 - x;
                d_sign = -1.0;
            }
            let (v, dv);
            if x < (0.15f32 / 2.0) as f64 {
                v = 0.5 * (1.0 - cos(TWO_PI * x / alpha));
                dv = 0.5 * TWO_PI * sin(TWO_PI * x / alpha) / alpha;
            } else {
                v = 1.0;
                dv = 0.0;
            }
            (v, d_sign * dv)
        });
    }
}

/// `SixSinesWaveProvider`: a 26-bit phase quadrant cubic-Hermite wave table oscillator lookup.
pub struct SixSinesWaveProvider {
    statics: &'static SixSinesStatics,
    /// Offset of the selected waveform in `simd_full_quad` (`simdQuad` pointer upstream).
    simd_quad: usize,
    pub fr_to_phase: f64,
}

impl Default for SixSinesWaveProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SixSinesWaveProvider {
    pub const N_POINTS: usize = N_POINTS;
    pub const N_QUADRANTS: usize = N_QUADRANTS;

    pub fn new() -> Self {
        Self::with_all_waves(false)
    }
    pub fn with_all_waves(allwaves: bool) -> Self {
        Self {
            statics: Self::initialize_statics(allwaves),
            simd_quad: 0,
            fr_to_phase: 0.0,
        }
    }

    /// Builds the static tables once; the first caller decides `all_waves`.
    pub fn initialize_statics(all_waves: bool) -> &'static SixSinesStatics {
        STATICS.get_or_init(|| SixSinesStatics::build(all_waves))
    }

    pub fn statics(&self) -> &'static SixSinesStatics {
        self.statics
    }

    pub fn set_sample_rate(&mut self, sr: f64) {
        self.fr_to_phase = (1u32 << 26) as f64 / sr;
    }

    pub fn set_wave_form(&mut self, wf: WaveForm) {
        let mut stwf = wf as usize;
        if stwf >= NUM_WAVEFORMS
            || self.statics.but_only_for_sine
            || stwf >= self.statics.n_waveforms
        {
            stwf = 0;
        }
        self.simd_quad = stwf * N_QUADRANTS * N_POINTS;
    }

    #[inline]
    pub fn d_phase(&self, fr: f32) -> i32 {
        (fr as f64 * self.fr_to_phase) as i32
    }

    /// phase is 26 bits, 12 of fractional, 12 of position in the table and 2 of quadrant
    #[inline]
    pub fn at(&self, ph: u32) -> f32 {
        const MASK: u32 = (1 << 12) - 1;
        const UMASK: u32 = (1 << 14) - 1;

        let lb = (ph & MASK) as usize;
        let ub = ((ph >> 12) & UMASK) as usize;

        let q = self.statics.simd_full_quad[self.simd_quad + ub];
        let c = self.statics.simd_cubic[lb];
        let r = [q[0] * c[0], q[1] * c[1], q[2] * c[2], q[3] * c[3]];
        // hadd(hadd(r, r)) lane 0
        (r[0] + r[1]) + (r[2] + r[3])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sine_lookup() {
        let mut p = SixSinesWaveProvider::with_all_waves(true);
        p.set_sample_rate(48000.0);
        let mut max_err = 0.0f64;
        let mut ph = 0u32;
        let dph = p.d_phase(441.0) as u32;
        for _ in 0..48000 {
            let v = p.at(ph) as f64;
            // the table maps 4096 phase steps per quadrant onto x = (i / 4095 + Q) / 4
            let q = ((ph >> 24) & 3) as f64;
            let pos = (ph & ((1 << 24) - 1)) as f64 / (1u32 << 12) as f64;
            let x = (pos / (N_POINTS - 1) as f64 + q) * 0.25;
            let expect = F64Ext::sin(2.0 * M_PI * x);
            max_err = max_err.max((v - expect).abs());
            ph = ph.wrapping_add(dph);
        }
        assert!(max_err < 1e-5, "{max_err}");
        let n = p.statics().n_waveforms;
        for wf in 0..n {
            // SAFETY: repr(usize), contiguous
            let w: WaveForm = unsafe { core::mem::transmute(wf) };
            p.set_wave_form(w);
            for k in 0..4096u32 {
                let v = p.at(k << 14);
                assert!(v.is_finite() && v.abs() < 2.5, "{wf} {v}");
            }
        }
    }
}
