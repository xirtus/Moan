// SPDX-License-Identifier: GPL-3.0-or-later
//! Polyphase IIR half-band filter for 2x up/downsampling: port of sst-filters
//! `HalfRateFilter.h` (Copyright 2019-2025 the Surge Synth Team; originally Surge's
//! `HalfRateFilter` by Claes Johanson / Vember Audio, coefficients from the HIIR-style allpass
//! design), GPL-3.0-or-later.
//!
//! Lanes are kept exactly as upstream: the working vector is `[L, L, R, R]` and the allpass
//! coefficients are `[A, B, A, B]`, so lane 0/2 run the A cascade and lane 1/3 the B cascade.
//! Quirks kept: `process_sample_u2` does not halve, and `process_sample_d2` returns the A lanes
//! of the second sample without the half-sample average.

use crate::local_bb::F4;

pub const HALFRATE_MAX_M: usize = 6;
/// `hr_BLOCK_SIZE`: the largest `nsamples` (at the higher rate) the block calls accept.
pub const HR_BLOCK_SIZE: usize = 256;

#[derive(Clone, Debug)]
pub struct HalfRateFilter {
    va: [F4; HALFRATE_MAX_M],
    vx0: [F4; HALFRATE_MAX_M],
    vx1: [F4; HALFRATE_MAX_M],
    vx2: [F4; HALFRATE_MAX_M],
    vy0: [F4; HALFRATE_MAX_M],
    vy1: [F4; HALFRATE_MAX_M],
    vy2: [F4; HALFRATE_MAX_M],
    oldout: F4,
    m: usize,
    steep: bool,
}

impl HalfRateFilter {
    /// `m`: FIR size 1..=6 (order 2m). `steep`: false for softer slopes, more attenuation and
    /// less stopband ripple.
    pub fn new(m: usize, steep: bool) -> Self {
        assert!(m <= HALFRATE_MAX_M);
        let mut s = HalfRateFilter {
            va: [F4::ZERO; HALFRATE_MAX_M],
            vx0: [F4::ZERO; HALFRATE_MAX_M],
            vx1: [F4::ZERO; HALFRATE_MAX_M],
            vx2: [F4::ZERO; HALFRATE_MAX_M],
            vy0: [F4::ZERO; HALFRATE_MAX_M],
            vy1: [F4::ZERO; HALFRATE_MAX_M],
            vy2: [F4::ZERO; HALFRATE_MAX_M],
            oldout: F4::ZERO,
            m,
            steep,
        };
        s.load_coefficients();
        s.reset();
        s
    }

    pub fn reset(&mut self) {
        for i in 0..self.m {
            self.vx0[i] = F4::ZERO;
            self.vx1[i] = F4::ZERO;
            self.vx2[i] = F4::ZERO;
            self.vy0[i] = F4::ZERO;
            self.vy1[i] = F4::ZERO;
            self.vy2[i] = F4::ZERO;
        }
        self.oldout = F4::ZERO;
    }

    fn set_coefficients(&mut self, ca: &[f32], cb: &[f32]) {
        for i in 0..self.m {
            self.va[i] = F4::set_ps(cb[i], ca[i], cb[i], ca[i]);
        }
    }

    fn load_coefficients(&mut self) {
        for i in 0..self.m {
            self.va[i] = F4::ZERO;
        }
        let order = self.m << 1;
        let (a, b): (&[f32], &[f32]) = if self.steep {
            match order {
                12 => (
                    &[
                        0.036681502163648017,
                        0.2746317593794541,
                        0.56109896978791948,
                        0.769741833862266,
                        0.8922608180038789,
                        0.962094548378084,
                    ],
                    &[
                        0.13654762463195771,
                        0.42313861743656667,
                        0.6775400499741616,
                        0.839889624849638,
                        0.9315419599631839,
                        0.9878163707328971,
                    ],
                ),
                10 => (
                    &[
                        0.051457617441190984,
                        0.35978656070567017,
                        0.6725475931034693,
                        0.8590884928249939,
                        0.9540209867860787,
                    ],
                    &[
                        0.18621906251989334,
                        0.529951372847964,
                        0.7810257527489514,
                        0.9141815687605308,
                        0.985475023014907,
                    ],
                ),
                8 => (
                    &[
                        0.07711507983241622,
                        0.4820706250610472,
                        0.7968204713315797,
                        0.9412514277740471,
                    ],
                    &[
                        0.2659685265210946,
                        0.6651041532634957,
                        0.8841015085506159,
                        0.9820054141886075,
                    ],
                ),
                6 => (
                    &[0.1271414136264853, 0.6528245886369117, 0.9176942834328115],
                    &[0.40056789819445626, 0.8204163891923343, 0.9763114515836773],
                ),
                4 => (
                    &[0.12073211751675449, 0.6632020224193995],
                    &[0.3903621872345006, 0.890786832653497],
                ),
                _ => (&[0.23647102099689224], &[0.7145421497126001]),
            }
        } else {
            match order {
                12 => (
                    &[
                        0.01677466677723562,
                        0.13902148819717805,
                        0.3325011117394731,
                        0.53766105314488,
                        0.7214184024215805,
                        0.8821858402078155,
                    ],
                    &[
                        0.06501319274445962,
                        0.23094129990840923,
                        0.4364942348420355,
                        0.6329609551399348,
                        0.80378086794111226,
                        0.9599687404800694,
                    ],
                ),
                10 => (
                    &[
                        0.02366831419883467,
                        0.18989476227180174,
                        0.43157318062118555,
                        0.6632020224193995,
                        0.860015542499582,
                    ],
                    &[
                        0.09056555904993387,
                        0.3078575723749043,
                        0.5516782402507934,
                        0.7652146863779808,
                        0.95247728378667541,
                    ],
                ),
                8 => (
                    &[
                        0.03583278843106211,
                        0.2720401433964576,
                        0.5720571972357003,
                        0.827124761997324,
                    ],
                    &[
                        0.1340901419430669,
                        0.4243248712718685,
                        0.7062921421386394,
                        0.9415030941737551,
                    ],
                ),
                6 => (
                    &[0.06029739095712437, 0.4125907203610563, 0.7727156537429234],
                    &[0.21597144456092948, 0.6043586264658363, 0.9238861386532906],
                ),
                4 => (
                    &[0.07986642623635751, 0.5453536510711322],
                    &[0.28382934487410993, 0.8344118914807379],
                ),
                _ => (&[0.23647102099689224], &[0.7145421497126001]),
            }
        };
        self.set_coefficients(a, b);
    }

    /// Run the allpass cascades over `o[..n]` (n even).
    fn run(&mut self, o: &mut [F4]) {
        for j in 0..self.m {
            let (mut tx0, mut tx1, mut tx2) = (self.vx0[j], self.vx1[j], self.vx2[j]);
            let (mut ty0, mut ty1, mut ty2) = (self.vy0[j], self.vy1[j], self.vy2[j]);
            let ta = self.va[j];
            for v in o.iter_mut() {
                tx2 = tx1;
                tx1 = tx0;
                tx0 = *v;
                ty2 = ty1;
                ty1 = ty0;
                ty0 = tx2 + (tx0 - ty2) * ta;
                *v = ty0;
            }
            self.vx0[j] = tx0;
            self.vx1[j] = tx1;
            self.vx2[j] = tx2;
            self.vy0[j] = ty0;
            self.vy1[j] = ty1;
            self.vy2[j] = ty2;
        }
    }

    /// Output stage shared by `process_block` and `process_block_U2`.
    fn emit(&mut self, o: &[F4], l: &mut [f32], r: &mut [f32], halve: bool) {
        for k in 0..o.len() {
            let mut vl = o[k][0] + self.oldout[0];
            let mut vr = o[k][2] + self.oldout[2];
            if halve {
                vl *= 0.5;
                vr *= 0.5;
            }
            l[k] = vl;
            r[k] = vr;
            self.oldout = F4::set_ps(o[k][3], o[k][3], o[k][1], o[k][1]);
        }
    }

    /// `process_block`: filter in place at the same rate (`nsamples` a multiple of 4, <= 256).
    pub fn process_block(&mut self, l: &mut [f32], r: &mut [f32], nsamples: usize) {
        let mut o = [F4::ZERO; HR_BLOCK_SIZE];
        let o = &mut o[..nsamples];
        for k in 0..nsamples {
            o[k] = F4::set_ps(r[k], r[k], l[k], l[k]);
        }
        self.run(o);
        self.emit(o, l, r, true);
    }

    /// `process_block_D2`: downsample `nsamples` (multiple of 8, <= 256) to `nsamples / 2`,
    /// written to `out` if given, else in place at the start of `l`/`r`.
    pub fn process_block_d2(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        nsamples: usize,
        out: Option<(&mut [f32], &mut [f32])>,
    ) {
        let mut ob = [F4::ZERO; HR_BLOCK_SIZE];
        let o = &mut ob[..nsamples];
        for k in 0..nsamples {
            o[k] = F4::set_ps(r[k], r[k], l[k], l[k]);
        }
        self.run(o);
        let (dl, dr): (&mut [f32], &mut [f32]) = match out {
            Some((a, b)) => (a, b),
            None => (l, r),
        };
        let mut k = 0;
        while k + 1 < nsamples {
            dl[k >> 1] = (o[k][1] + o[k + 1][0]) * 0.5;
            dr[k >> 1] = (o[k + 1][2] + o[k][3]) * 0.5;
            k += 2;
        }
    }

    fn u2(
        &mut self,
        l_in: &[f32],
        r_in: &[f32],
        l: &mut [f32],
        r: &mut [f32],
        nsamples: usize,
        halve: bool,
    ) {
        let mut ob = [F4::ZERO; HR_BLOCK_SIZE];
        let o = &mut ob[..nsamples];
        for i in 0..nsamples / 2 {
            o[2 * i] = F4::set_ps(r_in[i], r_in[i], l_in[i], l_in[i]);
            o[2 * i + 1] = F4::ZERO;
        }
        self.run(o);
        self.emit(o, l, r, halve);
    }

    /// `process_block_U2`: upsample `nsamples / 2` inputs to `nsamples` outputs (multiple of 8,
    /// <= 256). Halves the amplitude, as Surge always has.
    pub fn process_block_u2(
        &mut self,
        l_in: &[f32],
        r_in: &[f32],
        l: &mut [f32],
        r: &mut [f32],
        nsamples: usize,
    ) {
        self.u2(l_in, r_in, l, r, nsamples, true);
    }

    /// `process_block_U2_fullscale`: as above without the halving.
    pub fn process_block_u2_fullscale(
        &mut self,
        l_in: &[f32],
        r_in: &[f32],
        l: &mut [f32],
        r: &mut [f32],
        nsamples: usize,
    ) {
        self.u2(l_in, r_in, l, r, nsamples, false);
    }

    /// `process_sample_U2`: one input sample to two (not halved).
    pub fn process_sample_u2(&mut self, l: f32, r: f32) -> ([f32; 2], [f32; 2]) {
        let mut o = [F4::set_ps(r, r, l, l), F4::ZERO];
        self.run(&mut o);
        let (mut lo, mut ro) = ([0.0f32; 2], [0.0f32; 2]);
        self.emit(&o, &mut lo, &mut ro, false);
        (lo, ro)
    }

    /// `process_sample_D2`: two input samples to one.
    pub fn process_sample_d2(&mut self, l: [f32; 2], r: [f32; 2]) -> (f32, f32) {
        let mut o = [
            F4::set_ps(r[0], r[0], l[0], l[0]),
            F4::set_ps(r[1], r[1], l[1], l[1]),
        ];
        self.run(&mut o);
        (o[1][0], o[1][2])
    }
}
