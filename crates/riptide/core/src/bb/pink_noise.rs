// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/PinkNoise.h` (Copyright 2019-2026 Paul Walker and the Surge
//! Synth Team, GPL-3.0-or-later).
//!
//! The pink noise algorithms here are "A New Shade of Pink" by Stefan Stenzel
//! (https://github.com/Stenzel/newshadeofpink), released by the original author into the public
//! domain; upstream is a single-header C++20 reformulation of the float variants (pink.h and
//! pink-low.h in that repo). Algorithm details: http://www.dspbricks.com/articles/pink-noise/
//! As such this file may be used outside a GPL context.

pub mod detail {
    //! 12-tap FIR coefficients, factored into two 6-tap halves so each half fits in a 64-entry
    //! lookup keyed by 6 bits of the LFSR. Tables are computed in double then narrowed to float,
    //! matching the original C macro precision.
    //! Coefficients: 1.190566, 0.162580, 0.002208, 0.025475, -0.001522, 0.007322,
    //!               0.001774, 0.004529, -0.001561, 0.000776, -0.000486, 0.002017

    pub const fn fcoef(scale: f64, c: f64, m: i32, shift: i32) -> f64 {
        scale * c * (2 * ((m >> shift) & 1) - 1) as f64
    }
    /// first table also subtracts the float-hack bias
    pub const fn fa(scale: f64, bias: f32, n: i32) -> f32 {
        (fcoef(scale, 1.190566, n, 0)
            + fcoef(scale, 0.162580, n, 1)
            + fcoef(scale, 0.002208, n, 2)
            + fcoef(scale, 0.025475, n, 3)
            + fcoef(scale, -0.001522, n, 4)
            + fcoef(scale, 0.007322, n, 5)
            - bias as f64) as f32
    }
    pub const fn fb(scale: f64, n: i32) -> f32 {
        (fcoef(scale, 0.001774, n, 0)
            + fcoef(scale, 0.004529, n, 1)
            + fcoef(scale, -0.001561, n, 2)
            + fcoef(scale, 0.000776, n, 3)
            + fcoef(scale, -0.000486, n, 4)
            + fcoef(scale, 0.002017, n, 5)) as f32
    }
    pub const fn make_fira(scale: f64, bias: f32) -> [f32; 64] {
        let mut r = [0.0f32; 64];
        let mut i = 0;
        while i < 64 {
            r[i] = fa(scale, bias, i as i32);
            i += 1;
        }
        r
    }
    pub const fn make_firb(scale: f64) -> [f32; 64] {
        let mut r = [0.0f32; 64];
        let mut i = 0;
        while i < 64 {
            r[i] = fb(scale, i as i32);
            i += 1;
        }
        r
    }

    /// Default 18-octave variant: scale 0.0625, bias 3.0
    pub const BIAS_DEFAULT: f32 = 3.0;
    pub const PFIRA_DEFAULT: [f32; 64] = make_fira(0.0625, BIAS_DEFAULT);
    pub const PFIRB_DEFAULT: [f32; 64] = make_firb(0.0625);

    /// Low variant: scale halved (0.03125) to make headroom for the extra slow octave swapped in
    /// via the secondary counter; bias halved to keep the float-hack mantissa stable across the
    /// wider integration range.
    pub const BIAS_LOW: f32 = 1.5;
    pub const PFIRA_LOW: [f32; 64] = make_fira(0.03125, BIAS_LOW);
    pub const PFIRB_LOW: [f32; 64] = make_firb(0.03125);

    /// Bit-reversed mask table indexed by an 8-bit overflowing counter. For each block of 16,
    /// slot 0 picks one of the slow octaves (the leading n<<7 in the original PM16 macro); the
    /// rest are fixed mid/upper octaves. Shared by both variants.
    pub const PNMASK: [u32; 256] = {
        const OUTER: [u32; 16] = [
            0, 0x08, 0x04, 0x08, 0x02, 0x08, 0x04, 0x08, 0x01, 0x08, 0x04, 0x08, 0x02, 0x08, 0x04,
            0x08,
        ];
        const INNER: [u32; 16] = [
            0, 0x4000, 0x2000, 0x4000, 0x1000, 0x4000, 0x2000, 0x4000, 0x0800, 0x4000, 0x2000,
            0x4000, 0x1000, 0x4000, 0x2000, 0x4000,
        ];
        let mut r = [0u32; 256];
        let mut i = 0;
        while i < 16 {
            let mut j = 0;
            while j < 16 {
                r[i * 16 + j] = if j == 0 { OUTER[i] << 7 } else { INNER[j] };
                j += 1;
            }
            i += 1;
        }
        r
    };
}

const STEP_MASKS: [i32; 15] = [
    0x040000, 0x020000, 0x040000, 0x010000, 0x040000, 0x020000, 0x040000, 0x008000, 0x040000,
    0x020000, 0x040000, 0x010000, 0x040000, 0x020000, 0x040000,
];

#[inline]
fn generate16_impl(
    out: &mut [f32],
    first_mask: i32,
    pinc: &mut i32,
    pdec: &mut i32,
    paccu: &mut f32,
    plfsr: &mut i32,
    fira: &[f32; 64],
    firb: &[f32; 64],
) {
    // Locals encourage register allocation; mirrors the original.
    let mut inc = *pinc;
    let mut dec = *pdec;
    let mut accu = *paccu;
    let mut lfsr = *plfsr;
    let mut o = 0usize;

    let mut step = |bitmask: i32| {
        let bit = lfsr >> 31;
        dec &= !bitmask;
        lfsr = lfsr.wrapping_shl(1);
        dec |= inc & bitmask;
        inc ^= bit & bitmask;
        let sample = accu;
        // Float-bits hack: bias keeps the exponent fixed so adding a small int to the bit
        // pattern integrates the mantissa.
        accu = f32::from_bits((accu.to_bits() as i32).wrapping_add(inc.wrapping_sub(dec)) as u32);
        lfsr ^= bit & 0x46000001;
        out[o] = sample + fira[(lfsr & 0x3F) as usize] + firb[((lfsr >> 6) & 0x3F) as usize];
        o += 1;
    };

    step(first_mask);
    for &m in STEP_MASKS.iter() {
        step(m);
    }

    *pinc = inc;
    *pdec = dec;
    *paccu = accu;
    *plfsr = lfsr;
}

/// 18-octave pink noise generator, after Stenzel "A New Shade of Pink". Multirate
/// construction: 18 binary noise sources clocked at f, f/2, f/4... are summed and shaped by a
/// 12-tap FIR (split into two 6-bit table lookups) to give a flat 1/f spectrum with no
/// multiplies or transcendentals on the audio path. Output is approximately bipolar in [-1, 1].
///
/// Generates samples in blocks of 16. Caller is responsible for buffering if a different block
/// size is needed.
#[derive(Clone, Copy, Debug)]
pub struct PinkNoise {
    plfsr: i32,
    pinc: i32,
    pdec: i32,
    paccu: f32,
    pncnt: u8,
}

impl Default for PinkNoise {
    fn default() -> Self {
        Self::new(Self::DEFAULT_SEED)
    }
}

impl PinkNoise {
    pub const DEFAULT_SEED: u32 = 0x5EED41F5;

    pub fn new(seed: u32) -> Self {
        let mut r = Self {
            plfsr: 0,
            pinc: 0,
            pdec: 0,
            paccu: 0.0,
            pncnt: 0,
        };
        r.reset(seed);
        r
    }

    pub fn reset(&mut self, seed: u32) {
        self.plfsr = (if seed != 0 { seed } else { Self::DEFAULT_SEED }) as i32;
        self.paccu = detail::BIAS_DEFAULT;
        self.pncnt = 0;
        self.pinc = 0x04CCCC;
        self.pdec = 0x04CCCC;
    }

    pub fn generate16(&mut self, out: &mut [f32]) {
        let mask = detail::PNMASK[self.pncnt as usize] as i32;
        self.pncnt = self.pncnt.wrapping_add(1);
        generate16_impl(
            out,
            mask,
            &mut self.pinc,
            &mut self.pdec,
            &mut self.paccu,
            &mut self.plfsr,
            &detail::PFIRA_DEFAULT,
            &detail::PFIRB_DEFAULT,
        );
    }
}

/// 20-octave variant of the same algorithm: when the primary mask LUT yields zero (the slowest
/// of the regular octaves, which would not toggle this block), a secondary 256x-slower counter
/// is consulted to inject two further octaves below. Useful if you want flatter response into
/// the sub-Hz region. FIR coefficients are scaled by 1/2 to keep amplitude in range, and the
/// float-hack bias is halved to match.
#[derive(Clone, Copy, Debug)]
pub struct PinkNoiseLow {
    plfsr: i32,
    pinc: i32,
    pdec: i32,
    paccu: f32,
    pncnt: u8,
    plcnt: u8,
}

impl Default for PinkNoiseLow {
    fn default() -> Self {
        Self::new(Self::DEFAULT_SEED)
    }
}

impl PinkNoiseLow {
    pub const DEFAULT_SEED: u32 = 0xFEEED1F5;

    pub fn new(seed: u32) -> Self {
        let mut r = Self {
            plfsr: 0,
            pinc: 0,
            pdec: 0,
            paccu: 0.0,
            pncnt: 0,
            plcnt: 0,
        };
        r.reset(seed);
        r
    }

    pub fn reset(&mut self, seed: u32) {
        self.plfsr = (if seed != 0 { seed } else { Self::DEFAULT_SEED }) as i32;
        self.paccu = detail::BIAS_LOW;
        self.pncnt = 0;
        self.plcnt = 0;
        self.pinc = 0x04CCCC;
        self.pdec = 0x04CCCC;
    }

    pub fn generate16(&mut self, out: &mut [f32]) {
        let mut mask = detail::PNMASK[self.pncnt as usize] as i32;
        self.pncnt = self.pncnt.wrapping_add(1);
        if mask == 0 {
            mask = (detail::PNMASK[self.plcnt as usize] >> 8) as i32;
            self.plcnt = self.plcnt.wrapping_add(1);
        }
        generate16_impl(
            out,
            mask,
            &mut self.pinc,
            &mut self.pdec,
            &mut self.paccu,
            &mut self.plfsr,
            &detail::PFIRA_LOW,
            &detail::PFIRB_LOW,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(mut gen: impl FnMut(&mut [f32])) {
        let mut buf = [0.0f32; 16];
        let mut sum = 0.0f64;
        let mut sq = 0.0f64;
        let n = 48000 / 16 * 10;
        let mut mx = 0.0f32;
        for _ in 0..n {
            gen(&mut buf);
            for &v in buf.iter() {
                assert!(v.is_finite());
                mx = mx.max(v.abs());
                sum += v as f64;
                sq += (v * v) as f64;
            }
        }
        let cnt = (n * 16) as f64;
        let mean = sum / cnt;
        let rms = (sq / cnt).sqrt();
        assert!(mx < 1.5, "{mx}");
        assert!(rms > 0.02 && rms < 1.0, "{rms}");
        assert!(mean.abs() < 0.3, "{mean}");
    }

    #[test]
    fn pink_bounded() {
        let mut p = PinkNoise::default();
        check(|b| p.generate16(b));
        let mut q = PinkNoiseLow::default();
        check(|b| q.generate16(b));
    }

    #[test]
    fn tables() {
        // fa(n = 63) = scale * sum(all coefs) - bias
        let s = 1.190566 + 0.162580 + 0.002208 + 0.025475 - 0.001522 + 0.007322;
        assert!((detail::PFIRA_DEFAULT[63] as f64 - (0.0625 * s - 3.0)).abs() < 1e-6);
        assert_eq!(detail::PNMASK[16], 0x08 << 7);
        assert_eq!(detail::PNMASK[1], 0x4000);
    }
}
