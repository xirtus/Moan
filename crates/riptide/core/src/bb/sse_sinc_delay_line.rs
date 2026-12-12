// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `sst/basic-blocks/dsp/SSESincDelayLine.h` (Copyright 2023 Paul
//! Walker and the Surge Synth Team / various authors), GPL-3.0-or-later. Surge's
//! `src/common/dsp/utilities/SSESincDelayLine.h` is an alias of this.
//!
//! Upstream keeps a raw pointer to the storage sinc table; here the table (the `sinctable`
//! slice of [`crate::bb::sinc::SurgeSincTables`]) is passed to the sinc `read` calls instead, so
//! the delay line has no borrow and can live in `'static` effect structs.

use crate::bb::fast_math::F32x4;
use crate::bb::sinc::{FIRIPOL_M, FIRIPOL_N};
#[allow(unused_imports)]
use crate::util::*;
use alloc::boxed::Box;
use alloc::vec;

/// `mechanics::sum_ps_to_ss`: (x0 + x2) + (x1 + x3).
#[inline(always)]
fn sum_ps_to_float(x: F32x4) -> f32 {
    let a0 = x[0] + x[2];
    let a1 = x[1] + x[3];
    a0 + a1
}

#[inline(always)]
fn load4(s: &[f32], i: usize) -> F32x4 {
    [s[i], s[i + 1], s[i + 2], s[i + 3]]
}

/// 12-tap sinc dot product exactly as upstream's three `mul_ps`/`add_ps` steps + hsum.
#[inline(always)]
fn sinc_dot<F: Fn(usize) -> F32x4>(pop4: F, sinctable: &[f32], sto: usize) -> f32 {
    let a = pop4(0);
    let b = load4(sinctable, sto);
    let mut o = [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]];
    let a = pop4(1);
    let b = load4(sinctable, sto + 4);
    for j in 0..4 {
        o[j] += a[j] * b[j];
    }
    let a = pop4(2);
    let b = load4(sinctable, sto + 8);
    for j in 0..4 {
        o[j] += a[j] * b[j];
    }
    sum_ps_to_float(o)
}

/// Upstream `cubic_ipol` (private copy of `Interpolators.h`).
#[inline]
fn cubic_ipol(y0: f32, y1: f32, y2: f32, y3: f32, mu: f32) -> f32 {
    let mu2 = mu * mu;
    let a0 = y3 - y2 - y0 + y1;
    let a1 = y0 - y1 - a0;
    let a2 = y2 - y0;
    let a3 = y1;
    a0 * mu * mu2 + a1 * mu2 + a2 * mu + a3
}

/// Encapsulates the SSE based SINC interpolation in COMBquad_SSE2, made available for other
/// uses. `COMB_SIZE` must be a power of two.
#[derive(Clone)]
pub struct SSESincDelayLine<const COMB_SIZE: usize> {
    pub buffer: Box<[f32]>,
    pub wp: i32,
}

impl<const COMB_SIZE: usize> Default for SSESincDelayLine<COMB_SIZE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const COMB_SIZE: usize> SSESincDelayLine<COMB_SIZE> {
    pub const COMB_SIZE: usize = COMB_SIZE;
    const MASK: i32 = COMB_SIZE as i32 - 1;

    pub fn new() -> Self {
        assert!(
            COMB_SIZE.is_power_of_two(),
            "COMB_SIZE must be a power of 2"
        );
        Self {
            buffer: vec![0.0f32; COMB_SIZE + FIRIPOL_N].into_boxed_slice(),
            wp: 0,
        }
    }

    #[inline]
    pub fn write(&mut self, f: f32) {
        let wp = self.wp as usize;
        self.buffer[wp] = f;
        self.buffer[wp + (wp < FIRIPOL_N) as usize * COMB_SIZE] = f;
        self.wp = (self.wp + 1) & Self::MASK;
    }

    /// Sinc-interpolated read; `sinctable` is `storage.sinc.sinctable`.
    #[inline]
    pub fn read(&self, sinctable: &[f32], delay: f32) -> f32 {
        let i_delay = delay as i32;
        let frac_delay = delay - i_delay as f32;
        let sinc_table_offset =
            ((1.0 - frac_delay) * FIRIPOL_M as f32) as i32 as usize * FIRIPOL_N * 2;

        // So basically we interpolate around FIRipol_N (the 12 sample sinc)
        // remembering that FIRoffset is the offset to center your table at
        // a point ( it is FIRipol_N >> 1)
        let read_ptr = ((self.wp - i_delay - (FIRIPOL_N as i32 >> 1)) & Self::MASK) as usize;

        let buf = &self.buffer;
        sinc_dot(
            |k| load4(buf, read_ptr + 4 * k),
            sinctable,
            sinc_table_offset,
        )
    }

    #[inline]
    pub fn read_linear(&self, delay: f32) -> f32 {
        let i_delay = delay as i32;
        let frac = delay - i_delay as f32;
        let rp = (self.wp - i_delay) & Self::MASK;
        let rpp = if rp == 0 { Self::MASK } else { rp - 1 };
        self.buffer[rp as usize] * (1.0 - frac) + self.buffer[rpp as usize] * frac
    }

    #[inline]
    pub fn read_zoh(&self, delay: f32) -> f32 {
        let i_delay = delay as i32;
        let rp = (self.wp - i_delay) & Self::MASK;
        let rpp = if rp == 0 { Self::MASK } else { rp - 1 };
        self.buffer[rpp as usize]
    }

    /// Cubic (4-tap Hermite) fractional read, matching readLinear's delay
    /// convention: at frac 0 returns delay iDelay, at frac 1 returns iDelay+1.
    #[inline]
    pub fn read_cubic(&self, delay: f32) -> f32 {
        let i_delay = delay as i32;
        let frac = delay - i_delay as f32;
        let rp = (self.wp - i_delay) & Self::MASK;
        let rm1 = (rp - 1) & Self::MASK;
        let rm2 = (rp - 2) & Self::MASK;
        let rp1 = (rp + 1) & Self::MASK;
        let b = &self.buffer;
        cubic_ipol(
            b[rp1 as usize],
            b[rp as usize],
            b[rm1 as usize],
            b[rm2 as usize],
            frac,
        )
    }

    #[inline]
    pub fn read_naively_at(&self, posn: i32) -> f32 {
        let posn = posn.clamp(0, COMB_SIZE as i32 - 1);
        self.buffer[posn as usize]
    }

    pub fn clear(&mut self) {
        for x in self.buffer.iter_mut() {
            *x = 0.0;
        }
        self.wp = 0;
    }
}

/// Similar to the above, but writes and reads four delay lines in parallel (one per lane).
/// Linear interpolation only for now.
#[derive(Clone)]
pub struct QuadDelayLine<const COMB_SIZE: usize> {
    pub buffer: Box<[f32]>,
    pub wp_sse: [i32; 4],
}

impl<const COMB_SIZE: usize> Default for QuadDelayLine<COMB_SIZE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const COMB_SIZE: usize> QuadDelayLine<COMB_SIZE> {
    pub const LINE_SIZE: i32 = COMB_SIZE as i32 / 4;
    const COMB_MASK: i32 = COMB_SIZE as i32 - 1;
    const LINE_OFFSETS: [i32; 4] = [0, Self::LINE_SIZE, Self::LINE_SIZE * 2, Self::LINE_SIZE * 3];

    pub fn new() -> Self {
        assert!(
            COMB_SIZE.is_power_of_two(),
            "COMB_SIZE must be a power of 2"
        );
        Self {
            buffer: vec![0.0f32; COMB_SIZE].into_boxed_slice(),
            wp_sse: Self::LINE_OFFSETS,
        }
    }

    pub fn write(&mut self, val: F32x4) {
        for j in 0..4 {
            self.buffer[self.wp_sse[j] as usize] = val[j];
        }
        for j in 0..4 {
            self.wp_sse[j] = (self.wp_sse[j] + 1) & Self::COMB_MASK;
        }
    }

    pub fn read(&self, delay: F32x4) -> F32x4 {
        let mut out = [0.0f32; 4];
        for j in 0..4 {
            let ip = delay[j] as i32;
            let frac = delay[j] - ip as f32;
            let rp = (self.wp_sse[j].wrapping_sub(ip)) & Self::COMB_MASK;
            // Note: upstream's SIMD blend uses combMask - 1 (= COMB_SIZE - 2) for the RP == 0
            // wrap, unlike the scalar line's COMB_SIZE - 1. Kept as upstream.
            let rpp = if rp == 0 { Self::COMB_MASK - 1 } else { rp - 1 };
            let buf_rp = self.buffer[rp as usize];
            let buf_rpp = self.buffer[rpp as usize];
            out[j] = buf_rp * (1.0 - frac) + buf_rpp * frac;
        }
        out
    }

    pub fn clear(&mut self) {
        for x in self.buffer.iter_mut() {
            *x = 0.0;
        }
        self.wp_sse = Self::LINE_OFFSETS;
    }
}

/// Sinc interpolation over an external buffer padded by FIRipol_N (==12) samples on either
/// side; indexing starts at sample 0 of your data:
///
/// ```text
/// 012345678901234     ...... n012345678901
///             ^               ^ pad zeroes at end
///             ^ your data and point 0 start here
/// ```
///
/// By default the buffer is a single channel, but interleaved n-channel data works with
/// `STRIDE = n`.
pub struct SSESincInterpolater<'a, const STRIDE: usize> {
    pub data: &'a [f32],
    pub frames: usize,
    pub offset: usize,
    pub sinctable: &'a [f32],
}

impl<'a, const STRIDE: usize> SSESincInterpolater<'a, STRIDE> {
    pub fn new(sinctable: &'a [f32], data: &'a [f32], frames: usize) -> Self {
        Self {
            data,
            frames,
            offset: FIRIPOL_N,
            sinctable,
        }
    }

    #[inline]
    pub fn pop4(&self, posn: usize) -> F32x4 {
        let d = self.data;
        [
            d[posn],
            d[posn + STRIDE],
            d[posn + 2 * STRIDE],
            d[posn + 3 * STRIDE],
        ]
    }

    #[inline]
    pub fn read(&self, posn: f32) -> f32 {
        let i_posn = posn as usize;
        let frac_posn = posn - i_posn as f32;
        let sinc_table_offset = (frac_posn * FIRIPOL_M as f32) as i32 as usize * FIRIPOL_N * 2;
        let read_ptr = STRIDE * (i_posn + (self.offset + 1) - (FIRIPOL_N >> 1));
        sinc_dot(
            |k| self.pop4(read_ptr + 4 * k * STRIDE),
            self.sinctable,
            sinc_table_offset,
        )
    }

    #[inline]
    pub fn read_linear(&self, posn: f32) -> f32 {
        let i_posn = posn as i32;
        let frac = posn - i_posn as f32;
        let rp = (i_posn + self.offset as i32) as usize;
        let rpp = rp + 1;
        self.data[STRIDE * rp] * (1.0 - frac) + self.data[STRIDE * rpp] * frac
    }

    #[inline]
    pub fn read_zoh(&self, posn: f32) -> f32 {
        let rp = (posn as i32 + self.offset as i32) as usize;
        self.data[STRIDE * rp]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bb::sinc::SurgeSincTables;
    use std::vec::Vec;

    #[test]
    fn impulse_delay_integer() {
        let st = SurgeSincTables::new_boxed();
        let mut d = SSESincDelayLine::<1024>::new();
        // write an impulse then zeros; sinc read(D) peaks D writes after the impulse
        let mut outs = Vec::new();
        for i in 0..200 {
            d.write(if i == 10 { 1.0 } else { 0.0 });
            outs.push(d.read(&st.sinctable, 37.0));
        }
        let (imax, vmax) =
            outs.iter()
                .enumerate()
                .fold((0, 0.0f32), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
        assert_eq!(imax, 10 + 37 - 1 + 0, "peak at {imax}");
        // the sinc table kernel peak is its 0.455 cutoff (unity DC gain over all taps)
        assert!((vmax - 0.455).abs() < 1e-4, "{vmax}");
        // linear read agrees on integer delays
        let mut d2 = SSESincDelayLine::<1024>::new();
        let mut lin = Vec::new();
        for i in 0..200 {
            d2.write(if i == 10 { 1.0 } else { 0.0 });
            lin.push(d2.read_linear(37.0));
        }
        let li = lin.iter().position(|&v| v == 1.0).unwrap();
        assert_eq!(li, imax);
    }

    #[test]
    fn fractional_delay_sine() {
        let st = SurgeSincTables::new_boxed();
        let mut d = SSESincDelayLine::<4096>::new();
        let w = 2.0 * core::f64::consts::PI * 500.0 / 48000.0;
        let delay = 123.37f32;
        let mut maxerr = 0.0f64;
        let mut maxlin = 0.0f64;
        let mut lind = SSESincDelayLine::<4096>::new();
        for n in 0..4000 {
            let x = (w * n as f64).sin() as f32;
            d.write(x);
            lind.write(x);
            let y = d.read(&st.sinctable, delay);
            let yl = lind.read_linear(delay);
            assert!(y.is_finite());
            if n > 500 {
                // read(d) right after a write returns the sample written d - 1 writes ago
                let expect = (w * (n as f64 - (delay as f64 - 1.0))).sin();
                maxerr = maxerr.max((y as f64 - expect).abs());
                maxlin = maxlin.max((yl as f64 - expect).abs());
            }
        }
        assert!(maxlin < 0.01, "lin {maxlin}");
        assert!(maxerr < 0.01, "sinc {maxerr}");
    }

    #[test]
    fn quad_delay() {
        let mut q = QuadDelayLine::<1024>::new();
        for i in 0..100 {
            let v = i as f32;
            q.write([v, v + 1000.0, v + 2000.0, v + 3000.0]);
        }
        let r = q.read([5.0, 5.5, 10.0, 1.0]);
        assert_eq!(r[0], 95.0);
        assert!((r[1] - 1094.5).abs() < 1e-3);
        assert_eq!(r[2], 2090.0);
        assert_eq!(r[3], 3099.0);
    }

    #[test]
    fn interpolater() {
        let st = SurgeSincTables::new_boxed();
        let mut data = std::vec![0.0f32; 12 + 100 + 12];
        for i in 0..100 {
            data[12 + i] = i as f32 * 0.01;
        }
        let si = SSESincInterpolater::<1>::new(&st.sinctable, &data, 100);
        assert!((si.read_linear(50.5) - 0.505).abs() < 1e-5);
        assert_eq!(si.read_zoh(50.5), 0.5);
        let r = si.read(50.0);
        assert!(r.is_finite());
    }
}
