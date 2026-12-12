// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of stmlib `fft/shy_fft.h` for the one instance Clouds uses:
//! `ShyFFT<float, 4096, RotationPhasor>` (real FFT, 12 passes, 256-entry bit-reversal LUT).
//! Copyright 2014 Emilie Gillet (Mutable Instruments), MIT licence (see NOTICE.md).
use core::mem::swap;

pub const FFT_SIZE: usize = 4096;
const NUM_PASSES: usize = 12;
const SQRT_2_DIV_2: f32 = 0.7071067811865476;

const fn bit_rev_256() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = (i as u8).reverse_bits();
        i += 1;
    }
    t
}
const BIT_REV_256: [u8; 256] = bit_rev_256();

#[inline(always)]
fn bit_rev(i: usize) -> usize {
    (((BIT_REV_256[i & 0xff] as usize) << 8) | BIT_REV_256[i >> 8] as usize) >> (16 - NUM_PASSES)
}

/// `RotationPhasor<float, 12>`.
#[derive(Default)]
struct RotationPhasor {
    sin_cos_lut: [f32; (NUM_PASSES - 3) * 2],
    cos: f32,
    sin: f32,
    real: f32,
    imag: f32,
}

impl RotationPhasor {
    fn init(&mut self) {
        for pass in 3..NUM_PASSES {
            let index = (pass - 3) << 1;
            let angle = core::f32::consts::PI / (1u32 << pass) as f32;
            // cosf / sinf of a float argument; computed in double and rounded.
            self.sin_cos_lut[index] = libm_cos(angle);
            self.sin_cos_lut[index + 1] = libm_sin(angle);
        }
    }
    #[inline(always)]
    fn start(&mut self, pass: usize) {
        let index = (pass - 3) << 1;
        self.cos = self.sin_cos_lut[index];
        self.real = self.cos;
        self.sin = self.sin_cos_lut[index + 1];
        self.imag = self.sin;
    }
    #[inline(always)]
    fn rotate(&mut self) {
        let temp = self.cos * self.real - self.sin * self.imag;
        self.sin = self.cos * self.imag + self.sin * self.real;
        self.cos = temp;
    }
}

#[inline]
fn libm_cos(x: f32) -> f32 {
    use symp_riptide_core::util::F64Ext;
    F64Ext::cos(x as f64) as f32
}
#[inline]
fn libm_sin(x: f32) -> f32 {
    use symp_riptide_core::util::F64Ext;
    F64Ext::sin(x as f64) as f32
}

#[derive(Default)]
pub struct ShyFft {
    phasor: RotationPhasor,
}

impl ShyFft {
    pub fn init(&mut self) {
        self.phasor.init();
    }

    /// `Direct(input, output)`; `input` is used as scratch ("fft_in is lost").
    pub fn direct(&mut self, input: &mut [f32], output: &mut [f32]) {
        let size = FFT_SIZE;
        let input = &mut input[..size];
        let output = &mut output[..size];
        // First and second pass.
        for i in (0..size).step_by(4) {
            let r0 = bit_rev(i);
            let r1 = r0 + 2 * (size >> 2);
            let r2 = r0 + (size >> 2);
            let r3 = r0 + 3 * (size >> 2);
            output[i + 1] = input[r0] - input[r1];
            output[i + 3] = input[r2] - input[r3];
            let a = input[r0] + input[r1];
            let b = input[r2] + input[r3];
            output[i] = a + b;
            output[i + 2] = a - b;
        }
        // Third pass (s = output, d = input).
        for i in (0..size).step_by(8) {
            let s = &*output;
            let d = &mut *input;
            d[i] = s[i] + s[i + 4];
            d[i + 4] = s[i] - s[i + 4];
            d[i + 2] = s[i + 2];
            d[i + 6] = s[i + 6];
            let v = (s[i + 5] - s[i + 7]) * SQRT_2_DIV_2;
            d[i + 1] = s[i + 1] + v;
            d[i + 3] = s[i + 1] - v;
            let v = (s[i + 5] + s[i + 7]) * SQRT_2_DIV_2;
            d[i + 5] = v + s[i + 3];
            d[i + 7] = v - s[i + 3];
        }
        // Remaining passes.
        let mut s: &mut [f32] = output;
        let mut d: &mut [f32] = input;
        let mut d_is_output = false;
        for pass in 3..NUM_PASSES {
            swap(&mut s, &mut d);
            d_is_output = !d_is_output;
            let n = 1usize << pass;
            let n_2 = n >> 1;
            for i in (0..size).step_by(n << 1) {
                d[i] = s[i] + s[i + n];
                d[i + n] = s[i] - s[i + n];
                d[i + n_2] = s[i + n_2];
                d[i + n + n_2] = s[i + n + n_2];
                self.phasor.start(pass);
                for j in 1..n_2 {
                    let c = self.phasor.cos;
                    let sn = self.phasor.sin;
                    let s1r = s[i + j];
                    let s2r = s[i + n + j];
                    let s1i = s[i + n_2 + j];
                    let s2i = s[i + n + n_2 + j];
                    let v = s2r * c - s2i * sn;
                    d[i + j] = s1r + v;
                    d[i + n - j] = s1r - v;
                    let v = s2r * sn + s2i * c;
                    d[i + n + j] = v + s1i;
                    d[i + 2 * n - j] = v - s1i;
                    self.phasor.rotate();
                }
            }
        }
        // Annoying additional data copy step.
        if !d_is_output {
            s.copy_from_slice(d);
        }
    }

    /// `Inverse(input, output)`; `input` is used as scratch ("ifft_in is lost").
    pub fn inverse(&mut self, input: &mut [f32], output: &mut [f32]) {
        let size = FFT_SIZE;
        let input = &mut input[..size];
        let output = &mut output[..size];
        {
            let mut s: &mut [f32] = &mut *input;
            let mut d: &mut [f32] = &mut *output;
            let mut d_is_output = true;
            let mut pass = NUM_PASSES - 1;
            while pass >= 3 {
                let n = 1usize << pass;
                let n_2 = n >> 1;
                for i in (0..size).step_by(n << 1) {
                    d[i] = s[i] + s[i + n];
                    d[i + n] = s[i] - s[i + n];
                    d[i + n_2] = s[i + n_2] * 2.0;
                    d[i + n + n_2] = s[i + n + n_2] * 2.0;
                    self.phasor.start(pass);
                    for j in 1..n_2 {
                        let sr = s[i + j];
                        let si_mj = s[i + n - j];
                        let si = s[i + n + j];
                        let si_nmj = s[i + 2 * n - j];
                        d[i + j] = sr + si_mj;
                        d[i + n_2 + j] = si - si_nmj;
                        let c = self.phasor.cos;
                        let sn = self.phasor.sin;
                        let vr = sr - si_mj;
                        let vi = si + si_nmj;
                        d[i + n + j] = vr * c + vi * sn;
                        d[i + n + n_2 + j] = vi * c - vr * sn;
                        self.phasor.rotate();
                    }
                }
                // Flip source and destination for the next pass.
                swap(&mut s, &mut d);
                d_is_output = !d_is_output;
                pass -= 1;
            }
            // Copy data if necessary.
            if d_is_output {
                d.copy_from_slice(s);
            }
        }
        // s = output, d = input
        for i in (0..size).step_by(8) {
            let s = &*output;
            let d = &mut *input;
            d[i] = s[i] + s[i + 4];
            d[i + 4] = s[i] - s[i + 4];
            d[i + 2] = s[i + 2] * 2.0;
            d[i + 6] = s[i + 6] * 2.0;
            d[i + 1] = s[i + 1] + s[i + 3];
            d[i + 3] = s[i + 5] - s[i + 7];
            let vr = s[i + 1] - s[i + 3];
            let vi = s[i + 5] + s[i + 7];
            d[i + 5] = (vr + vi) * SQRT_2_DIV_2;
            d[i + 7] = (vi - vr) * SQRT_2_DIV_2;
        }
        // First and second pass (s = input, d = output).
        for (k, i) in (0..size).step_by(4).enumerate() {
            let s = &input[k * 4..k * 4 + 4];
            let r0 = bit_rev(i);
            let r1 = r0 + 2 * (size >> 2);
            let r2 = r0 + (size >> 2);
            let r3 = r0 + 3 * (size >> 2);
            let b_0 = s[0] + s[2];
            let b_2 = s[0] - s[2];
            let b_1 = s[1] * 2.0;
            let b_3 = s[3] * 2.0;
            output[r0] = b_0 + b_1;
            output[r1] = b_0 - b_1;
            output[r2] = b_2 + b_3;
            output[r3] = b_2 - b_3;
        }
    }
}
