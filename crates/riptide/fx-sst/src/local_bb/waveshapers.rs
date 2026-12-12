// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of the parts of sst-waveshapers (`WaveshaperTables.h`, `Saturators.h`, `Effects.h`,
//! `Rectifiers.h`, `ADAA.h`, `DCBlocker.h`, `WaveshaperLUT.h`, `Fuzzes.h`; Copyright 2019-2026
//! the Surge Synth Team, GPL-3.0-or-later) that the rotary speaker uses.
//! TODO(dedupe): move to core (core's `ws_tables` is a placeholder at the time of writing).
//!
//! The rotary speaker feeds all four SIMD lanes the same value and reads lane 0, so the quad
//! state is kept as one scalar lane here; the lanes are identical upstream.
//! Differences from upstream: `rcp_ps` (TANH, DIGI, ADAA) is an exact reciprocal.
use super::ops::{cvt_round, rcp_ps, sse_max, sse_min};
use alloc::boxed::Box;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// sst `WaveshaperType` ids used by the rotary speaker (values match the upstream enum).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wst {
    Soft = 1,
    Hard = 2,
    Asym = 3,
    Sine = 4,
    Digital = 5,
    Fwrectify = 10,
    Fuzzsoft = 25,
    Ojd = 41,
}

pub struct WsTables {
    pub soft: [f32; 1024],
    pub hard: [f32; 1024],
    pub asym: [f32; 1024],
    pub sine: [f32; 1024],
    pub digital: [f32; 1024],
    /// `LUTBase<1024, FuzzTable<1>>` built from a fresh `portable_minstd_rand(2112)`.
    pub fuzz1: [f32; 1025],
}

fn shafted_tanh(x: f64) -> f64 {
    (x.exp() - (-x * 1.2).exp()) / (x.exp() + (-x).exp())
}

impl WsTables {
    pub fn new() -> Box<Self> {
        let mut t = Box::new(WsTables {
            soft: [0.0; 1024],
            hard: [0.0; 1024],
            asym: [0.0; 1024],
            sine: [0.0; 1024],
            digital: [0.0; 1024],
            fuzz1: [0.0; 1025],
        });
        let mult = 1.0 / 32.0;
        for i in 0..1024 {
            let x = (i as f64 - 512.0) * mult;
            t.soft[i] = x.tanh() as f32;
            let mut h = (x.abs().powf(5.0)).tanh().powf(0.2) as f32;
            if x < 0.0 {
                h = -h;
            }
            t.hard[i] = h;
            t.asym[i] = (shafted_tanh(x + 0.5) as f32 as f64 - shafted_tanh(0.5)) as f32;
            t.sine[i] = ((i as f64 - 512.0) * core::f64::consts::PI / 512.0).sin() as f32;
            t.digital[i] = x.tanh() as f32;
        }
        // FuzzTable<1>: range = 0.1f, dist = uniform_real_distribution<float>(-range, range)
        let mut g: u32 = 2112;
        let range = 0.1f32;
        let dx = (2.0f64 / 1024.0) as f32;
        for i in 0..1025 {
            let x = (i as f32 * dx) as f64 - 1.0;
            let x = x as f32;
            g = ((g as u64 * 48271) % 2147483647) as u32;
            let gc = (g - 1) as f32 / 2147483648.0f32;
            let d = (range - -range) * gc + -range;
            t.fuzz1[i] = x * (1.0 - range) + d;
        }
        t
    }

    /// sst `lookup_waveshape` (double precision variant) for the table shapers.
    pub fn lookup(&self, ws: Wst, x: f64) -> f64 {
        let mut x = x;
        x *= 32.0;
        x += 512.0;
        let e = super::ops::cvt_trunc_f64(x);
        let a = (x - e as f32 as f64) as f32;
        if e > 0x3fd {
            return 1.0;
        }
        if e < 1 {
            return -1.0;
        }
        let tab = match ws {
            Wst::Soft => &self.soft,
            Wst::Hard => &self.hard,
            Wst::Asym => &self.asym,
            Wst::Sine => &self.sine,
            _ => &self.digital,
        };
        ((1.0 - a) * tab[(e & 0x3ff) as usize] + a * tab[((e + 1) & 0x3ff) as usize]) as f64
    }
}

/// One lane of `QuadWaveshaperState`. `init` is an uninitialised member upstream (the rotary
/// speaker never sets it); it starts false here.
#[derive(Clone, Copy, Debug, Default)]
pub struct WsState {
    pub r: [f32; 4],
    pub init: bool,
}

#[inline]
fn clip(x: f32, drive: f32) -> f32 {
    sse_max(sse_min(x * drive, 1.0), -1.0)
}
#[inline]
fn tanh_ws(x: f32, drive: f32) -> f32 {
    let x = x * drive;
    let xx = x * x;
    let denom = 27.0 + 9.0 * xx;
    let y = x * (27.0 + xx);
    let y = y * rcp_ps(denom);
    sse_max(sse_min(y, 1.0), -1.0)
}
#[inline]
fn dc_block(s: &mut WsState, x: f32) -> f32 {
    let fac = 0.9999f32;
    let dx = x - s.r[0];
    let filtval = dx + fac * s.r[1];
    s.r[0] = x;
    s.r[1] = filtval;
    s.init = false;
    filtval
}

/// Clamp of a packed int16 into `[lo, hi]` after `packs_epi32` saturation.
#[inline]
fn pack_clamp(e: i32, hi: i32) -> i32 {
    let e16 = e.clamp(-32768, 32767);
    e16.min(hi).max(0)
}

impl WsTables {
    /// `GetQuadWaveshaper(ws)(state, in, drive)`, lane 0.
    pub fn quad(&self, ws: Wst, s: &mut WsState, input: f32, drive: f32) -> f32 {
        match ws {
            Wst::Sine => {
                // SINUS_SSE2<false>
                let x = input * drive;
                let x = x * 256.0 + 512.0;
                let e = cvt_round(x);
                let a = x - e as f32;
                let e = pack_clamp(e, 0x3fe);
                let ws0 = self.sine[(e & 0x3ff) as usize];
                let ws1 = self.sine[((e + 1) & 0x3ff) as usize];
                (1.0 - a) * ws0 + a * ws1
            }
            Wst::Digital => {
                // DIGI_SSE2
                let invdrive = rcp_ps(drive);
                let a = cvt_round(0.5 + invdrive * (16.0 * input));
                drive * (0.0625 * (a as f32 - 0.5))
            }
            Wst::Ojd => {
                let x = input * drive;
                let pm17 = -1.7f32;
                let p11 = 1.1f32;
                let pm03 = -0.3f32;
                let p09 = 0.9f32;
                let den_low = 1.0f32 / (4.0 * (1.0 - 0.3f32));
                let den_high = 1.0f32 / (4.0 * (1.0 - 0.9f32));
                let mask_neg = x <= pm17;
                let mask_pos = x >= p11;
                let mask_low = !mask_neg && x < pm03;
                let mask_high = !mask_pos && x > p09;
                let mask_mid = x >= pm03 && x <= p09;
                let xlow = x - pm03;
                let v_low = xlow + den_low * (xlow * xlow) + pm03;
                let xhi = x - p09;
                let v_hi = xhi - den_high * (xhi * xhi) + p09;
                let sel = |m: bool, v: f32| if m { v } else { 0.0 };
                ((sel(mask_neg, -1.0) + sel(mask_low, v_low))
                    + (sel(mask_high, v_hi) + sel(mask_pos, 1.0)))
                    + sel(mask_mid, x)
            }
            Wst::Fwrectify => {
                // ADAA_FULL_WAVE: CLIP then ADAA<fwrect_kernel, 0, 1>
                let x = clip(input, drive);
                let sgn = if x >= 0.0 { 1.0f32 } else { -1.0 };
                let f = sgn * x;
                let ad = f * (x * 0.5);
                let x_prior = s.r[0];
                let ad_prior = s.r[1];
                let dx = x - x_prior;
                let dad = ad - ad_prior;
                let tol = 0.0001f64 as f32;
                let ltt = (dx < tol && dx > -tol) || s.init;
                let dx_div = rcp_ps(if ltt { tol } else { dx });
                let f_from_ad = dad * dx_div;
                let r = if ltt { f } else { f_from_ad };
                s.r[0] = x;
                s.r[1] = ad;
                s.init = false;
                r
            }
            Wst::Fuzzsoft => {
                // TableEval<FuzzTable<1>, 1024, TANH>: dcBlock<0,1>(WS_PM1_LUT<1024>(TANH(x)))
                let y = tanh_ws(input, drive);
                let n = 1024.0f32;
                let x = y * (n / 2.0) + n / 2.0;
                let e = cvt_round(sse_max(sse_min(x, n - 1.0), 0.0));
                let frac = x - e as f32;
                let e = e.clamp(-32768, 32767) as usize;
                let lut = (1.0 - frac) * self.fuzz1[e] + frac * self.fuzz1[e + 1];
                dc_block(s, lut)
            }
            // The table shapers never reach the quad path in the rotary speaker.
            Wst::Soft | Wst::Hard | Wst::Asym => clip(input, drive),
        }
    }
}
