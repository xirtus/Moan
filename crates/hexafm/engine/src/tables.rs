// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed-point lookup tables, ported from MSFA `sin.cc`, `exp2.cc`, `freqlut.cc`
//! (Copyright 2012 Google Inc., Apache-2.0) and Dexed `EngineMkI.cpp` / `EngineOpl.cpp`
//! (Copyright Pascal Gauthier, GPL-3).

pub const LG_N: u32 = 6;
pub const N: usize = 1 << LG_N;

const SIN_LG: u32 = 10;
const SIN_SIZE: usize = 1 << SIN_LG;
const EXP2_LG: u32 = 10;
const EXP2_SIZE: usize = 1 << EXP2_LG;
pub const MKI_SIZE: usize = 1024;

/// Sample-rate independent tables. Built once per engine instance (not on the audio thread).
pub struct Tables {
    sintab: [i32; SIN_SIZE << 1],
    exp2tab: [i32; EXP2_SIZE << 1],
    pub mki_sinlog: [u16; MKI_SIZE],
    pub mki_sinexp: [u16; MKI_SIZE],
}

impl Tables {
    pub fn new() -> Self {
        let mut t = Tables {
            sintab: [0; SIN_SIZE << 1],
            exp2tab: [0; EXP2_SIZE << 1],
            mki_sinlog: [0; MKI_SIZE],
            mki_sinexp: [0; MKI_SIZE],
        };
        // --- Sin::init (integer rotation, SIN_DELTA layout) ---
        let dphase = 2.0 * core::f64::consts::PI / SIN_SIZE as f64;
        let c = libm::floor(libm::cos(dphase) * (1u64 << 30) as f64 + 0.5) as i64;
        let s = libm::floor(libm::sin(dphase) * (1u64 << 30) as f64 + 0.5) as i64;
        const R: i64 = 1 << 29;
        let mut u: i64 = 1 << 30;
        let mut v: i64 = 0;
        for i in 0..SIN_SIZE / 2 {
            let val = ((v as i32).wrapping_add(32)) >> 6;
            t.sintab[(i << 1) + 1] = val;
            t.sintab[((i + SIN_SIZE / 2) << 1) + 1] = -val;
            let tt = (u * s + v * c + R) >> 30;
            u = (u * c - v * s + R) >> 30;
            v = tt;
        }
        for i in 0..SIN_SIZE - 1 {
            t.sintab[i << 1] = t.sintab[(i << 1) + 3] - t.sintab[(i << 1) + 1];
        }
        t.sintab[(SIN_SIZE << 1) - 2] = -t.sintab[(SIN_SIZE << 1) - 1];

        // --- Exp2::init ---
        let inc = libm::exp2(1.0 / EXP2_SIZE as f64);
        let mut y = (1u64 << 30) as f64;
        for i in 0..EXP2_SIZE {
            t.exp2tab[(i << 1) + 1] = libm::floor(y + 0.5) as i32;
            y *= inc;
        }
        for i in 0..EXP2_SIZE - 1 {
            t.exp2tab[i << 1] = t.exp2tab[(i << 1) + 3] - t.exp2tab[(i << 1) + 1];
        }
        t.exp2tab[(EXP2_SIZE << 1) - 2] =
            ((1u32 << 31).wrapping_sub(t.exp2tab[(EXP2_SIZE << 1) - 1] as u32)) as i32;

        // --- EngineMkI tables (float precision, as in Dexed) ---
        let reso = MKI_SIZE as f32;
        for i in 0..MKI_SIZE {
            let x1 = libm::sin(((0.5 + i as f64) / reso as f64) * core::f64::consts::PI / 2.0) as f32;
            t.mki_sinlog[i] = libm::roundf(-1024.0 * libm::log2f(x1)) as u16;
            let e = (libm::pow(2.0, (i as f32 / reso) as f64) - 1.0) as f32 * 4096.0;
            t.mki_sinexp[i] = libm::roundf(e) as u16;
        }
        t
    }

    /// MSFA `Sin::lookup`: Q24 phase in, Q24 amplitude out.
    #[inline(always)]
    pub fn sin(&self, phase: i32) -> i32 {
        const SHIFT: i32 = 24 - SIN_LG as i32;
        let lowbits = phase & ((1 << SHIFT) - 1);
        let idx = ((phase >> (SHIFT - 1)) & (((SIN_SIZE - 1) as i32) << 1)) as usize;
        // SAFETY of indexing: idx <= 2046, idx + 1 <= 2047.
        let dy = self.sintab[idx];
        let y0 = self.sintab[idx + 1];
        y0.wrapping_add(((dy as i64 * lowbits as i64) >> SHIFT) as i32)
    }

    /// MSFA `Exp2::lookup`: Q24 in, Q24 out.
    #[inline(always)]
    pub fn exp2(&self, x: i32) -> i32 {
        const SHIFT: i32 = 24 - EXP2_LG as i32;
        let lowbits = x & ((1 << SHIFT) - 1);
        let idx = ((x >> (SHIFT - 1)) & (((EXP2_SIZE - 1) as i32) << 1)) as usize;
        let dy = self.exp2tab[idx];
        let y0 = self.exp2tab[idx + 1];
        let y = y0.wrapping_add(((dy as i64 * lowbits as i64) >> SHIFT) as i32);
        let sh = 6 - (x >> 24);
        if sh <= 0 {
            y.wrapping_shl((-sh).min(31) as u32)
        } else if sh >= 31 {
            0
        } else {
            y >> sh
        }
    }
}

impl Default for Tables {
    fn default() -> Self {
        Self::new()
    }
}

/// Everything that depends on the sample rate (MSFA `Freqlut`, `Lfo`, `PitchEnv`,
/// `Env`, `Porta` statics, gathered per engine instance instead of global).
pub struct SrCtx {
    pub sample_rate: f64,
    freqlut: [i32; 1025],
    /// Env::sr_multiplier, Q24.
    pub env_sr_mult: u32,
    pub pitchenv_unit: i32,
    pub lfo_unit: u32,
    pub lfo_ratio: u32,
    pub porta_rates: [i32; 128],
    pub porta_gliss: [i32; 128],
}

const FREQ_LG: u32 = 10;
const FREQ_SHIFT: i32 = 24 - FREQ_LG as i32;
const MAX_LOGFREQ_INT: i32 = 20;

impl SrCtx {
    pub fn new(sample_rate: f64) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate >= 8000.0 { sample_rate } else { 44100.0 };
        let mut c = SrCtx {
            sample_rate: sr,
            freqlut: [0; 1025],
            env_sr_mult: 0,
            pitchenv_unit: 0,
            lfo_unit: 0,
            lfo_ratio: 0,
            porta_rates: [0; 128],
            porta_gliss: [0; 128],
        };
        let mut y = (1u64 << (24 + MAX_LOGFREQ_INT)) as f64 / sr;
        let inc = libm::pow(2.0, 1.0 / (1 << FREQ_LG) as f64);
        for v in c.freqlut.iter_mut() {
            *v = libm::floor(y + 0.5) as i64 as i32;
            y *= inc;
        }
        c.env_sr_mult = ((44100.0 / sr) * (1u64 << 24) as f64) as u32;
        c.pitchenv_unit = (N as f64 * (1u64 << 24) as f64 / (21.3 * sr) + 0.5) as i32;
        c.lfo_unit = (N as f64 * 25190424.0 / sr + 0.5) as i32 as u32;
        c.lfo_ratio = (4437500000.0 * N as f64 / sr) as u32;
        let step = ((1 << 24) / 12) as f64;
        for i in 0..128 {
            let sps = 2100.0 * libm::pow(2.0, -0.062 * i as f64);
            c.porta_rates[i] = (0.5 + step * (sps / sr * N as f64)) as i32;
            let sps = 1300.0 * libm::pow(2.0, -0.062 * i as f64);
            c.porta_gliss[i] = (0.5 + step * (sps / sr * N as f64)) as i32;
        }
        c
    }

    /// MSFA `Freqlut::lookup`: log frequency (Q24, 1.0 = one octave) to phase increment.
    #[inline]
    pub fn freq(&self, logfreq: i32) -> i32 {
        let ix = ((logfreq & 0xffffff) >> FREQ_SHIFT) as usize;
        let y0 = self.freqlut[ix];
        let y1 = self.freqlut[ix + 1];
        let lowbits = logfreq & ((1 << FREQ_SHIFT) - 1);
        let y = y0.wrapping_add((((y1 - y0) as i64 * lowbits as i64) >> FREQ_SHIFT) as i32);
        let sh = MAX_LOGFREQ_INT - (logfreq >> 24);
        if sh < 0 {
            y.wrapping_shl((-sh).min(31) as u32)
        } else if sh >= 31 {
            0
        } else {
            y >> sh
        }
    }
}
