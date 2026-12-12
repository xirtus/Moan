// SPDX-License-Identifier: MIT
//! stmlib `ShyFFT<float, 4096, RotationPhasor>` (Copyright 2013 Emilie Gillet, MIT):
//! real FFT in Hartley-like packed layout, input buffer used as scratch.

const NUM_PASSES: usize = 12;
const SIZE: usize = 1 << NUM_PASSES;
const SQRT_2_DIV_2: f32 = 0.7071067811865476;

/// `cosf/sinf(pi / 2^pass)` for passes 3..11, as computed by glibc.
static SIN_COS: [(f32, f32); 9] = [
    (f32::from_bits(0x3f6c835e), f32::from_bits(0x3ec3ef16)),
    (f32::from_bits(0x3f7b14be), f32::from_bits(0x3e47c5c2)),
    (f32::from_bits(0x3f7ec46d), f32::from_bits(0x3dc8bd36)),
    (f32::from_bits(0x3f7fb10f), f32::from_bits(0x3d48fb30)),
    (f32::from_bits(0x3f7fec43), f32::from_bits(0x3cc90ab0)),
    (f32::from_bits(0x3f7ffb11), f32::from_bits(0x3c490e90)),
    (f32::from_bits(0x3f7ffec4), f32::from_bits(0x3bc90f88)),
    (f32::from_bits(0x3f7fffb1), f32::from_bits(0x3b490fc6)),
    (f32::from_bits(0x3f7fffec), f32::from_bits(0x3ac90fd6)),
];

const fn bit_rev_256() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        // R6(0), R6(2), R6(1), R6(3) with R2(n) = n, n+128, n+64, n+192 etc.
        let d0 = [0, 2, 1, 3][i >> 6];
        let d1 = [0, 2, 1, 3][(i >> 4) & 3];
        let d2 = [0, 2, 1, 3][(i >> 2) & 3];
        let d3 = [0, 2, 1, 3][i & 3];
        t[i] = (d0 + d1 * 4 + d2 * 16 + d3 * 64) as u8;
        i += 1;
    }
    t
}
static BIT_REV_256: [u8; 256] = bit_rev_256();

struct Phasor {
    cos: f32,
    sin: f32,
    real: f32,
    imag: f32,
}

impl Phasor {
    #[inline]
    fn start(pass: usize) -> Self {
        let (c, s) = SIN_COS[pass - 3];
        Self { cos: c, sin: s, real: c, imag: s }
    }
    #[inline]
    fn rotate(&mut self) {
        let temp = self.cos * self.real - self.sin * self.imag;
        self.sin = self.cos * self.imag + self.sin * self.real;
        self.cos = temp;
    }
}

#[inline]
fn r0_of(i: usize) -> usize {
    (((BIT_REV_256[i & 0xff] as usize) << 8) | BIT_REV_256[i >> 8] as usize) >> (16 - NUM_PASSES)
}

fn direct_pass(s: &[f32], d: &mut [f32], pass: usize) {
    let n = 1 << pass;
    let n_2 = n >> 1;
    let mut i = 0;
    while i < SIZE {
        let s1r = i;
        let s2r = s1r + n;
        let dr = i;
        let di = dr + n;
        d[dr] = s[s1r] + s[s2r];
        d[di] = s[s1r] - s[s2r];
        d[dr + n_2] = s[s1r + n_2];
        d[di + n_2] = s[s2r + n_2];
        let s1i = s1r + n_2;
        let s2i = s1i + n;
        let mut ph = Phasor::start(pass);
        for j in 1..n_2 {
            let c = ph.cos;
            let sn = ph.sin;
            let v = s[s2r + j] * c - s[s2i + j] * sn;
            d[dr + j] = s[s1r + j] + v;
            d[di - j] = s[s1r + j] - v;
            let v = s[s2r + j] * sn + s[s2i + j] * c;
            d[di + j] = v + s[s1i + j];
            d[di + n - j] = v - s[s1i + j];
            ph.rotate();
        }
        i += n << 1;
    }
}

/// `Direct(input, output)`; `input` is overwritten.
pub fn direct(input: &mut [f32], output: &mut [f32]) {
    let mut di = 0;
    let mut i = 0;
    while i < SIZE {
        let r0 = r0_of(i);
        let r1 = r0 + 2 * (SIZE >> 2);
        let r2 = r0 + (SIZE >> 2);
        let r3 = r0 + 3 * (SIZE >> 2);
        output[di + 1] = input[r0] - input[r1];
        output[di + 3] = input[r2] - input[r3];
        let a = input[r0] + input[r1];
        let b = input[r2] + input[r3];
        output[di] = a + b;
        output[di + 2] = a - b;
        di += 4;
        i += 4;
    }
    {
        let s = &*output;
        let d = &mut *input;
        let mut i = 0;
        while i < SIZE {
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
            i += 8;
        }
    }
    // After the second stage s = output, d = input; each pass swaps first.
    let mut d_is_output = false;
    for pass in 3..NUM_PASSES {
        d_is_output = !d_is_output;
        if d_is_output {
            direct_pass(input, output, pass);
        } else {
            direct_pass(output, input, pass);
        }
    }
    if !d_is_output {
        output[..SIZE].copy_from_slice(&input[..SIZE]);
    }
}

fn inverse_pass(s: &[f32], d: &mut [f32], pass: usize) {
    let n = 1 << pass;
    let n_2 = n >> 1;
    let mut i = 0;
    while i < SIZE {
        let sr = i;
        let si = sr + n;
        let d1r = i;
        let d2r = d1r + n;
        d[d1r] = s[sr] + s[si];
        d[d2r] = s[sr] - s[si];
        d[d1r + n_2] = s[sr + n_2] * 2.0;
        d[d2r + n_2] = s[si + n_2] * 2.0;
        let d1i = d1r + n_2;
        let d2i = d1i + n;
        let mut ph = Phasor::start(pass);
        for j in 1..n_2 {
            d[d1r + j] = s[sr + j] + s[si - j];
            d[d1i + j] = s[si + j] - s[si + n - j];
            let c = ph.cos;
            let sn = ph.sin;
            let vr = s[sr + j] - s[si - j];
            let vi = s[si + j] + s[si + n - j];
            d[d2r + j] = vr * c + vi * sn;
            d[d2i + j] = vi * c - vr * sn;
            ph.rotate();
        }
        i += n << 1;
    }
}

/// `Inverse(input, output)`; `input` is overwritten.
pub fn inverse(input: &mut [f32], output: &mut [f32]) {
    // s = input, d = output
    let mut s_is_input = true;
    let mut pass = NUM_PASSES - 1;
    while pass >= 3 {
        if s_is_input {
            inverse_pass(input, output, pass);
        } else {
            inverse_pass(output, input, pass);
        }
        // d == output  <=>  s_is_input
        s_is_input = !s_is_input;
        pass -= 1;
    }
    // now d == output iff s_is_input is false? d is the other of s.
    let d_is_output = s_is_input;
    if d_is_output {
        // copy s (= input) to output
        output[..SIZE].copy_from_slice(&input[..SIZE]);
    }
    {
        let s = &*output;
        let d = &mut *input;
        let mut i = 0;
        while i < SIZE {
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
            i += 8;
        }
    }
    let mut si = 0;
    let mut i = 0;
    while i < SIZE {
        let r0 = r0_of(i);
        let r1 = r0 + 2 * (SIZE >> 2);
        let r2 = r0 + (SIZE >> 2);
        let r3 = r0 + 3 * (SIZE >> 2);
        let s = &*input;
        let b_0 = s[si] + s[si + 2];
        let b_2 = s[si] - s[si + 2];
        let b_1 = s[si + 1] * 2.0;
        let b_3 = s[si + 3] * 2.0;
        output[r0] = b_0 + b_1;
        output[r1] = b_0 - b_1;
        output[r2] = b_2 + b_3;
        output[r3] = b_2 - b_3;
        si += 4;
        i += 4;
    }
}
