// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-filters `HalfRateFilter.h` (polyphase IIR allpass half-band up/down sampler).
//! Copyright the Surge Synth Team; Vember Audio (pre-2018).
// TODO(dedupe): move to core::bb

pub const HALFRATE_MAX_M: usize = 6;
const HR_BLOCK_SIZE: usize = 256;

type V4 = [f32; 4];

/// sst `HalfRateFilter(M, steep)`. Lanes are (L·A, L·B, R·A, R·B) as in the SSE original.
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

const STEEP: [(&[f32], &[f32]); 6] = [
    (&[0.23647102099689224], &[0.7145421497126001]),
    (
        &[0.12073211751675449, 0.6632020224193995],
        &[0.3903621872345006, 0.890786832653497],
    ),
    (
        &[0.1271414136264853, 0.6528245886369117, 0.9176942834328115],
        &[0.40056789819445626, 0.8204163891923343, 0.9763114515836773],
    ),
    (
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
    (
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
    (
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
];

const SOFT: [(&[f32], &[f32]); 6] = [
    (&[0.23647102099689224], &[0.7145421497126001]),
    (
        &[0.07986642623635751, 0.5453536510711322],
        &[0.28382934487410993, 0.8344118914807379],
    ),
    (
        &[0.06029739095712437, 0.4125907203610563, 0.7727156537429234],
        &[0.21597144456092948, 0.6043586264658363, 0.9238861386532906],
    ),
    (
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
    (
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
    (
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
];

impl HalfRateFilter {
    pub fn new(m: usize, steep: bool) -> Self {
        assert!(m >= 1 && m <= HALFRATE_MAX_M);
        let mut s = Self {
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
        s.load_coefficients();
        s.reset();
        s
    }

    fn load_coefficients(&mut self) {
        // order = 2*M; orders other than 2..12 fall back to the order-2 set as upstream.
        let tbl = if self.steep { &STEEP } else { &SOFT };
        let (ca, cb) = tbl[self.m - 1];
        for i in 0..self.m {
            self.va[i] = [ca[i], cb[i], ca[i], cb[i]];
        }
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

    fn cascade(&mut self, o: &mut [V4]) {
        for j in 0..self.m {
            let (mut tx0, mut tx1, mut tx2) = (self.vx0[j], self.vx1[j], self.vx2[j]);
            let (mut ty0, mut ty1, mut ty2) = (self.vy0[j], self.vy1[j], self.vy2[j]);
            let ta = self.va[j];
            for ok in o.iter_mut() {
                tx2 = tx1;
                tx1 = tx0;
                tx0 = *ok;
                ty2 = ty1;
                ty1 = ty0;
                for l in 0..4 {
                    ty0[l] = tx2[l] + (tx0[l] - ty2[l]) * ta[l];
                }
                *ok = ty0;
            }
            self.vx0[j] = tx0;
            self.vx1[j] = tx1;
            self.vx2[j] = tx2;
            self.vy0[j] = ty0;
            self.vy1[j] = ty1;
            self.vy2[j] = ty2;
        }
    }

    /// Non-resampling half-band (used e.g. by the frequency shifter as a Hilbert-ish pair).
    pub fn process_block(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let mut o = [[0.0f32; 4]; HR_BLOCK_SIZE];
        for k in 0..n {
            o[k] = [l[k], l[k], r[k], r[k]];
        }
        self.cascade(&mut o[..n]);
        for k in 0..n {
            l[k] = (o[k][0] + self.oldout[0]) * 0.5;
            r[k] = (o[k][2] + self.oldout[2]) * 0.5;
            self.oldout = [o[k][1], o[k][1], o[k][3], o[k][3]];
        }
    }

    /// Decimate by two in place: `n` input samples, first `n/2` entries of l/r become output.
    pub fn process_block_d2(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let mut o = [[0.0f32; 4]; HR_BLOCK_SIZE];
        for k in 0..n {
            o[k] = [l[k], l[k], r[k], r[k]];
        }
        self.cascade(&mut o[..n]);
        for i in 0..n / 2 {
            let k = 2 * i;
            l[i] = (o[k][1] + o[k + 1][0]) * 0.5;
            r[i] = (o[k][3] + o[k + 1][2]) * 0.5;
        }
    }

    /// Decimate by two into separate outputs.
    pub fn process_block_d2_to(
        &mut self,
        l: &[f32],
        r: &[f32],
        n: usize,
        ol: &mut [f32],
        or: &mut [f32],
    ) {
        let mut o = [[0.0f32; 4]; HR_BLOCK_SIZE];
        for k in 0..n {
            o[k] = [l[k], l[k], r[k], r[k]];
        }
        self.cascade(&mut o[..n]);
        for i in 0..n / 2 {
            let k = 2 * i;
            ol[i] = (o[k][1] + o[k + 1][0]) * 0.5;
            or[i] = (o[k][3] + o[k + 1][2]) * 0.5;
        }
    }

    fn u2_impl<const HALF: bool>(
        &mut self,
        lin: &[f32],
        rin: &[f32],
        ol: &mut [f32],
        or: &mut [f32],
        n: usize,
    ) {
        let mut o = [[0.0f32; 4]; HR_BLOCK_SIZE];
        for i in 0..n / 2 {
            o[2 * i] = [lin[i], lin[i], rin[i], rin[i]];
            o[2 * i + 1] = [0.0; 4];
        }
        self.cascade(&mut o[..n]);
        for k in 0..n {
            let mut vl = o[k][0] + self.oldout[0];
            let mut vr = o[k][2] + self.oldout[2];
            if HALF {
                vl *= 0.5;
                vr *= 0.5;
            }
            ol[k] = vl;
            or[k] = vr;
            self.oldout = [o[k][1], o[k][1], o[k][3], o[k][3]];
        }
    }

    /// Upsample by two: `n` is the *output* length. (Halves amplitude, as upstream.)
    pub fn process_block_u2(
        &mut self,
        lin: &[f32],
        rin: &[f32],
        ol: &mut [f32],
        or: &mut [f32],
        n: usize,
    ) {
        self.u2_impl::<true>(lin, rin, ol, or, n);
    }

    pub fn process_block_u2_fullscale(
        &mut self,
        lin: &[f32],
        rin: &[f32],
        ol: &mut [f32],
        or: &mut [f32],
        n: usize,
    ) {
        self.u2_impl::<false>(lin, rin, ol, or, n);
    }
}
