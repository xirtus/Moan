// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-filters `HalfRateFilter.h` (the polyphase allpass half-band up/down sampler),
//! up/down block paths. The four SSE lanes are `[A_L, B_L, A_R, B_R]`: two allpass cascades per
//! channel with the `a` / `b` coefficient sets. sst-filters: Copyright 2019-2026 the Surge Synth
//! Team, GPL-3.0-or-later.
// TODO(dedupe): move to core::bb (shared with the filters crate)

pub const HALFRATE_MAX_M: usize = 6;
pub const HR_BLOCK_SIZE: usize = 256;

type V4 = [f32; 4];

#[inline]
fn ap(tx2: V4, tx0: V4, ty2: V4, a: V4) -> V4 {
    [
        tx2[0] + (tx0[0] - ty2[0]) * a[0],
        tx2[1] + (tx0[1] - ty2[1]) * a[1],
        tx2[2] + (tx0[2] - ty2[2]) * a[2],
        tx2[3] + (tx0[3] - ty2[3]) * a[3],
    ]
}

#[derive(Clone, Debug)]
pub struct HalfRateFilter {
    va: [V4; HALFRATE_MAX_M],
    vx0: [V4; HALFRATE_MAX_M],
    vx1: [V4; HALFRATE_MAX_M],
    vx2: [V4; HALFRATE_MAX_M],
    vy0: [V4; HALFRATE_MAX_M],
    vy1: [V4; HALFRATE_MAX_M],
    vy2: [V4; HALFRATE_MAX_M],
    oldout: V4,
    m: usize,
    steep: bool,
}

impl HalfRateFilter {
    pub fn new(m: usize, steep: bool) -> Self {
        assert!(m <= HALFRATE_MAX_M && m >= 1);
        let mut f = HalfRateFilter {
            va: [[0.0; 4]; HALFRATE_MAX_M],
            vx0: [[0.0; 4]; HALFRATE_MAX_M],
            vx1: [[0.0; 4]; HALFRATE_MAX_M],
            vx2: [[0.0; 4]; HALFRATE_MAX_M],
            vy0: [[0.0; 4]; HALFRATE_MAX_M],
            vy1: [[0.0; 4]; HALFRATE_MAX_M],
            vy2: [[0.0; 4]; HALFRATE_MAX_M],
            oldout: [0.0; 4],
            m,
            steep,
        };
        f.load_coefficients();
        f.reset();
        f
    }

    pub fn reset(&mut self) {
        for i in 0..self.m {
            self.vx0[i] = [0.0; 4];
            self.vx1[i] = [0.0; 4];
            self.vx2[i] = [0.0; 4];
            self.vy0[i] = [0.0; 4];
            self.vy1[i] = [0.0; 4];
            self.vy2[i] = [0.0; 4];
        }
        self.oldout = [0.0; 4];
    }

    fn set_coefficients(&mut self, ca: &[f32], cb: &[f32]) {
        for i in 0..self.m {
            // SIMD_MM(set_ps)(cB, cA, cB, cA) -> lanes [cA, cB, cA, cB]
            self.va[i] = [ca[i], cb[i], ca[i], cb[i]];
        }
    }

    fn load_coefficients(&mut self) {
        for i in 0..self.m {
            self.va[i] = [0.0; 4];
        }
        let order = self.m << 1;
        if self.steep {
            match order {
                12 => self.set_coefficients(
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
                10 => self.set_coefficients(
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
                8 => self.set_coefficients(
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
                6 => self.set_coefficients(
                    &[0.1271414136264853, 0.6528245886369117, 0.9176942834328115],
                    &[0.40056789819445626, 0.8204163891923343, 0.9763114515836773],
                ),
                4 => self.set_coefficients(
                    &[0.12073211751675449, 0.6632020224193995],
                    &[0.3903621872345006, 0.890786832653497],
                ),
                _ => self.set_coefficients(&[0.23647102099689224], &[0.7145421497126001]),
            }
        } else {
            match order {
                12 => self.set_coefficients(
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
                10 => self.set_coefficients(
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
                8 => self.set_coefficients(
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
                6 => self.set_coefficients(
                    &[0.06029739095712437, 0.4125907203610563, 0.7727156537429234],
                    &[0.21597144456092948, 0.6043586264658363, 0.9238861386532906],
                ),
                4 => self.set_coefficients(
                    &[0.07986642623635751, 0.5453536510711322],
                    &[0.28382934487410993, 0.8344118914807379],
                ),
                _ => self.set_coefficients(&[0.23647102099689224], &[0.7145421497126001]),
            }
        }
    }

    #[inline]
    fn run_cascade(&mut self, o: &mut [V4], n: usize) {
        for j in 0..self.m {
            let mut tx0 = self.vx0[j];
            let mut tx1 = self.vx1[j];
            let mut tx2;
            let mut ty0 = self.vy0[j];
            let mut ty1 = self.vy1[j];
            let mut ty2;
            let ta = self.va[j];
            // the C++ seeds tx2 / ty2 from state too, but they are overwritten before use
            tx2 = self.vx2[j];
            ty2 = self.vy2[j];
            let _ = (tx2, ty2);
            for k in 0..n {
                tx2 = tx1;
                tx1 = tx0;
                tx0 = o[k];
                ty2 = ty1;
                ty1 = ty0;
                ty0 = ap(tx2, tx0, ty2, ta);
                o[k] = ty0;
            }
            self.vx0[j] = tx0;
            self.vx1[j] = tx1;
            self.vx2[j] = tx2;
            self.vy0[j] = ty0;
            self.vy1[j] = ty1;
            self.vy2[j] = ty2;
        }
    }

    /// `process_block_D2`: in place, `nsamples` in, `nsamples / 2` out (front of the buffers).
    pub fn process_block_d2(&mut self, l: &mut [f32], r: &mut [f32], nsamples: usize) {
        debug_assert!(nsamples <= HR_BLOCK_SIZE && nsamples % 8 == 0);
        let mut o = [[0.0f32; 4]; HR_BLOCK_SIZE];
        for k in 0..nsamples {
            o[k] = [l[k], l[k], r[k], r[k]];
        }
        self.run_cascade(&mut o, nsamples);
        for j in 0..(nsamples / 2) {
            let e = o[2 * j];
            let od = o[2 * j + 1];
            l[j] = (e[1] + od[0]) * 0.5;
            r[j] = (od[2] + e[3]) * 0.5;
        }
    }

    fn process_block_u2_impl<const FACTOR_OF_TWO: bool>(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        nsamples: usize,
    ) {
        debug_assert!(nsamples <= HR_BLOCK_SIZE && nsamples % 8 == 0);
        let mut o = [[0.0f32; 4]; HR_BLOCK_SIZE];
        for k in (0..nsamples).step_by(2) {
            let i = k >> 1;
            o[k] = [l[i], l[i], r[i], r[i]];
            o[k + 1] = [0.0; 4];
        }
        self.run_cascade(&mut o, nsamples);
        for k in 0..nsamples {
            let mut vl = o[k][0] + self.oldout[0];
            let mut vr = o[k][2] + self.oldout[2];
            if FACTOR_OF_TWO {
                vl *= 0.5;
                vr *= 0.5;
            }
            l[k] = vl;
            r[k] = vr;
            self.oldout = [o[k][1], o[k][1], o[k][3], o[k][3]];
        }
    }

    /// `process_block_U2`: in place, `nsamples / 2` in (front of the buffers), `nsamples` out.
    /// Halves the amplitude, like the original Surge half-rate filter.
    pub fn process_block_u2(&mut self, l: &mut [f32], r: &mut [f32], nsamples: usize) {
        self.process_block_u2_impl::<true>(l, r, nsamples)
    }

    pub fn process_block_u2_fullscale(&mut self, l: &mut [f32], r: &mut [f32], nsamples: usize) {
        self.process_block_u2_impl::<false>(l, r, nsamples)
    }
}
