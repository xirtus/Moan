//! Integrated 8-channel Householder Feedback Delay Network (FDN) Acoustic Space.
//!
//! Pre-allocated fixed buffers, zero heap allocations, prime-length delays with
//! 1-pole HF absorption for natural chamber/hall acoustic radiation.

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};

const FDN_CHANNELS: usize = 8;
const MAX_FDN_DELAY: usize = 4096;
const FDN_MASK: usize = MAX_FDN_DELAY - 1;

// Mutually prime delay lengths (at 48 kHz: ~18 ms to ~56 ms)
const BASE_DELAYS_48K: [usize; FDN_CHANNELS] = [863, 1031, 1229, 1453, 1699, 1973, 2287, 2657];

#[derive(Clone)]
pub struct FdnSpace {
    bufs: [[f32; MAX_FDN_DELAY]; FDN_CHANNELS],
    write_idx: [usize; FDN_CHANNELS],
    delays: [usize; FDN_CHANNELS],
    lp: [f32; FDN_CHANNELS],
    feedback: f32,
    damp: f32,
}

impl FdnSpace {
    pub fn new(sample_rate: f32) -> Self {
        let ratio = (sample_rate / 48_000.0).clamp(0.5, 2.0);
        let mut delays = [0usize; FDN_CHANNELS];
        for i in 0..FDN_CHANNELS {
            delays[i] = ((BASE_DELAYS_48K[i] as f32 * ratio) as usize).clamp(64, MAX_FDN_DELAY - 8);
        }
        Self {
            bufs: [[0.0; MAX_FDN_DELAY]; FDN_CHANNELS],
            write_idx: [0; FDN_CHANNELS],
            delays,
            lp: [0.0; FDN_CHANNELS],
            feedback: 0.78,
            damp: 0.35,
        }
    }

    pub fn clear(&mut self) {
        for ch in 0..FDN_CHANNELS {
            self.bufs[ch].fill(0.0);
            self.write_idx[ch] = 0;
            self.lp[ch] = 0.0;
        }
    }

    /// Process mono instrument signal into stereo room output `(wet_l, wet_r)`.
    #[inline]
    pub fn process(&mut self, mono_in: f32) -> (f32, f32) {
        let mut rd = [0.0_f32; FDN_CHANNELS];
        let mut sum = 0.0_f32;

        for ch in 0..FDN_CHANNELS {
            let ridx = self.write_idx[ch].wrapping_sub(self.delays[ch]) & FDN_MASK;
            let raw = self.bufs[ch][ridx];
            // 1-pole HF absorption
            let lpf = raw + self.damp * (self.lp[ch] - raw);
            self.lp[ch] = lpf;
            rd[ch] = lpf;
            sum += lpf;
        }

        // Householder orthogonal mixing matrix: H = I - (2/N) * 1*1^T
        let householder_term = sum * (2.0 / FDN_CHANNELS as f32);
        let in_scaled = mono_in * 0.25;

        for ch in 0..FDN_CHANNELS {
            let mixed = (rd[ch] - householder_term) * self.feedback;
            let sign = if ch & 1 == 0 { 1.0 } else { -1.0 };
            let w = self.write_idx[ch];
            self.bufs[ch][w] = mixed + in_scaled * sign;
            self.write_idx[ch] = (w + 1) & FDN_MASK;
        }

        let wet_l = (rd[0] + rd[2] + rd[4] + rd[6]) * 0.35;
        let wet_r = (rd[1] + rd[3] + rd[5] + rd[7]) * 0.35;
        (wet_l, wet_r)
    }
}

/// Smooth soft-clip safety limiter preventing any output > ±1.0.
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax < 0.85 {
        x
    } else {
        x.signum() * (0.85 + 0.15 * ((ax - 0.85) / 0.15).tanh())
    }
}
