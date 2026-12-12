// SPDX-License-Identifier: GPL-3.0-or-later
//! Bonsai. Port of sst-effects `Bonsai.h` (Copyright 2018-2026 the Surge Synth Team,
//! GPL-3.0-or-later; DSP designed by Jarvis "Bonsai" Holmes) as wired by Surge's
//! `BonsaiEffect.cpp/.h`.
//!
//! Parameter groups:
//! - Input (1): `gain_in`
//! - Bass Boost (5): `bass_boost` (extendable; deform 0 = stereo, 1 = mono-summed),
//!   `bass_distort`
//! - Saturation (11): `tape_bias_mode`, `tape_dist_mode`, `tape_sat`
//! - Noise (19): `noise_sensitivity`, `noise_gain`
//! - Output (25): `dull`, `gain_out`, `mix`
//!
//! Slot 11 is unused. Defaults come from the sst metadata.
//!
//! Upstream quirks kept: `coef4000` is computed at 3000 Hz; in mono bass mode (deform 1) the
//! boosted signal goes to the left channel only (the right output is the dry right input);
//! in the bass path `lerp2` is computed but its product is overwritten by the clamp; the noise
//! generator state is stored in a float, so the LCG state is rounded every block.
use crate::local_bb::fast_math::fasttanh;
use crate::local_bb::ops::{cvt_trunc, Block};
use crate::local_bb::params::*;
use core::f64::consts::PI;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 5] = [
    ("Input", 1),
    ("Bass Boost", 5),
    ("Saturation", 11),
    ("Noise", 19),
    ("Output", 25),
];

pub const B_GAIN_IN: usize = 0;
pub const B_BASS_BOOST: usize = 1;
pub const B_BASS_DISTORT: usize = 2;
pub const B_TAPE_BIAS_MODE: usize = 3;
pub const B_TAPE_DIST_MODE: usize = 4;
pub const B_TAPE_SAT: usize = 5;
pub const B_NOISE_SENSITIVITY: usize = 6;
pub const B_NOISE_GAIN: usize = 7;
pub const B_DULL: usize = 8;
pub const B_GAIN_OUT: usize = 9;
pub const B_MIX: usize = 10;
const NUM_PARAMS: usize = 11;

pub const BDM_INV_SINH: i32 = 0;
pub const BDM_TANH: i32 = 1;
pub const BDM_TANH_APPROX_FOLDBACK: i32 = 2;
pub const BDM_SINE: i32 = 3;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::float("Gain", -24.0, 24.0, 0.0),
    Pmd::float("Amount", -24.0, 24.0, 0.0),
    Pmd::float("Distort", 0.0, 1.0, 0.25),
    Pmd::int("Bias Filter", 0.0, 1.0, 0.0),
    Pmd::int("Type", 0.0, 3.0, 0.0),
    Pmd::float("Amount", 0.0, 1.0, 0.25),
    Pmd::float("Sensitivity", 0.0, 1.0, 0.25),
    Pmd::float("Gain", -24.0, 24.0, -12.0),
    Pmd::float("Dull", 0.0, 1.0, 0.0),
    Pmd::float("Gain", -24.0, 24.0, 0.0),
    Pmd::float("Mix", 0.0, 1.0, 1.0),
];

const BS: usize = BLOCK_SIZE;
type B = Block;
const Z: B = [0.0; BS];

// ---- scalar helpers ----

/// `freq_sr_to_alpha_reaktor` (evaluated in double, as upstream).
#[inline]
pub fn freq_sr_to_alpha_reaktor(freq: f32, sr: f32) -> f32 {
    let inn = (0.5 * PI).min(0.001f64.max(freq as f64) * (PI / sr as f64)) as f32;
    let i = inn as f64;
    let tanapprox = ((((0.0388452 - 0.0896638 * i) * i + 1.00005) * i)
        / ((0.0404318 - 0.430871 * i) * i + 1.0)) as f32;
    tanapprox / (tanapprox + 1.0)
}
#[inline]
fn rerange01(inn: f32, l2: f32, h2: f32) -> f32 {
    inn * (h2 - l2) + l2
}
#[inline]
fn invsq(inn: f32) -> f32 {
    let inv = 1.0 - inn;
    1.0 - inv * inv
}
#[inline]
fn sgn(v: f32) -> i32 {
    (0.0 < v) as i32 - (v < 0.0) as i32
}
#[inline]
fn inv_sinh_core(scaledown: f32, level: f32) -> f32 {
    let abs2x = 2.0 * scaledown.abs();
    let lg = (abs2x + (abs2x * abs2x + 1.0).sqrt()).ln();
    (lg as f64 * 0.5 * sgn(scaledown) as f64 * level as f64) as f32
}
#[inline]
fn fasttanh78(x: f32) -> f32 {
    let x2 = x * x;
    let num = x * (2027025.0 + x2 * (270270.0 + x2 * (6930.0 + x2 * 36.0)));
    let den = 2027025.0 + x2 * (945945.0 + x2 * (51975.0 + x2 * (630.0 + x2)));
    num / den
}
#[inline]
fn fasttanh_foldback(x: f32) -> f32 {
    let x2 = x * x;
    let num = x * 5.0 * (21.0 + x2 * 2.0);
    let den = 105.0 + 0.6825 * (x2 as f64) * ((45.0 + x2 * 6.0) as f64);
    (num as f64 / den) as f32
}
#[inline]
fn sech(x: f32) -> f32 {
    2.0 / (x.exp() + (-x).exp())
}
#[inline]
fn clip_sine_tanh1(x: f32) -> f32 {
    let a = (sech((x as f64 * 0.125) as f32) as f64 + 0.125) * x.sin() as f64;
    (a + 0.5 * fasttanh78((x as f64 * 0.125) as f32) as f64) as f32
}

// ---- block helpers ----

#[inline]
fn onepole_lp_arr(last: &mut f32, coef: &B, src: &B, dst: &mut B) {
    for i in 0..BS {
        let d = (src[i] - *last) * coef[i];
        dst[i] = d + *last;
        *last = d + dst[i];
    }
}
#[inline]
fn onepole_lp(last: &mut f32, coef: f32, src: &B, dst: &mut B) {
    for i in 0..BS {
        let d = (src[i] - *last) * coef;
        dst[i] = d + *last;
        *last = d + dst[i];
    }
}
#[inline]
fn onepole_lp_const(last: &mut f32, coef: f32, src: f32, dst: &mut B) {
    for i in 0..BS {
        let d = (src - *last) * coef;
        dst[i] = d + *last;
        *last = d + dst[i];
    }
}
#[inline]
fn onepole_hp(last: &mut f32, coef: f32, src: &B, dst: &mut B) {
    let mut lp = Z;
    onepole_lp(last, coef, src, &mut lp);
    for i in 0..BS {
        dst[i] = src[i] - lp[i];
    }
}
#[inline]
fn onepole_hp_arr(last: &mut f32, coef: &B, src: &B, dst: &mut B) {
    let mut lp = Z;
    onepole_lp_arr(last, coef, src, &mut lp);
    for i in 0..BS {
        dst[i] = src[i] - lp[i];
    }
}
#[inline]
fn mul_to(a: &B, b: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = a[i] * b[i];
    }
}
#[inline]
fn mul_s_to(a: &B, s: f32, dst: &mut B) {
    for i in 0..BS {
        dst[i] = a[i] * s;
    }
}
#[inline]
fn mul_in(a: &mut B, b: &B) {
    for i in 0..BS {
        a[i] *= b[i];
    }
}
#[inline]
fn mul_s_in(a: &mut B, s: f32) {
    for i in 0..BS {
        a[i] *= s;
    }
}
#[inline]
fn sum2_to(a: &B, b: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = a[i] + b[i];
    }
}
#[inline]
fn sum2_in(a: &mut B, b: &B) {
    for i in 0..BS {
        a[i] += b[i];
    }
}
#[inline]
fn sum3_to(a: &B, b: &B, c: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = a[i] + b[i] + c[i];
    }
}
#[inline]
fn minus2_to(a: &B, b: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = a[i] - b[i];
    }
}
#[inline]
fn minus2_in(a: &mut B, b: &B) {
    for i in 0..BS {
        a[i] -= b[i];
    }
}
#[inline]
fn blockabs_to(a: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = a[i].abs();
    }
}
#[inline]
fn blockabs_in(a: &mut B) {
    for x in a.iter_mut() {
        *x = x.abs();
    }
}
/// `fmax(fmin(src, m), -m)`
#[inline]
fn clampbi(m: f32, src: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = fmax(fmin(src[i], m), -m);
    }
}
#[inline]
fn fmax(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        b
    } else if b.is_nan() {
        a
    } else if a > b {
        a
    } else {
        b
    }
}
#[inline]
fn fmin(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        b
    } else if b.is_nan() {
        a
    } else if a < b {
        a
    } else {
        b
    }
}
#[inline]
fn unit_delay(last: &mut f32, src: &B, dst: &mut B) {
    dst[0] = *last;
    for i in 1..BS {
        dst[i] = src[i - 1];
    }
    *last = src[BS - 1];
}
#[inline]
fn clip_inv_sinh_arr(level: &B, src: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = inv_sinh_core(src[i] / level[i], level[i]);
    }
}
#[inline]
fn clip_inv_sinh_il(invlevel: f32, level: f32, src: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = inv_sinh_core(invlevel * src[i], level);
    }
}
#[inline]
fn clip_tanh78_arr(level: &B, src: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = fasttanh78(src[i] / level[i]) * level[i];
    }
}
#[inline]
fn clip_tanh78_il(invlevel: f32, level: f32, src: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = fasttanh78(invlevel * src[i]) * level;
    }
}
#[inline]
fn clip_tanh_foldback_arr(level: &B, src: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = fasttanh_foldback(src[i] / level[i]) * level[i];
    }
}
#[inline]
fn clip_sine_tanh_arr(level: &B, src: &B, dst: &mut B) {
    for i in 0..BS {
        dst[i] = clip_sine_tanh1(src[i] / level[i]) * level[i];
    }
}
#[inline]
fn super_simple_noise(last: i32) -> i32 {
    (last as u32).wrapping_mul(1103515245).wrapping_add(12345) as i32
}
/// `noise<blockSize>(float &last, dst)`: the LCG state round-trips through a float.
#[inline]
fn noise(last: &mut f32, dst: &mut B) {
    let mut temp = [0i32; BS];
    temp[0] = super_simple_noise(cvt_trunc(*last));
    for i in 1..BS {
        temp[i] = super_simple_noise(temp[i - 1]);
    }
    *last = temp[BS - 1] as f32;
    for i in 0..BS {
        dst[i] = (4.656700025584826e-10 * temp[i] as f32 as f64) as f32;
    }
}
#[inline]
fn high_shelf_arr(last: &mut f32, coef: f32, gain: &B, src: &B, dst: &mut B) {
    let mut hp = Z;
    onepole_hp(last, coef, src, &mut hp);
    mul_in(&mut hp, gain);
    sum2_to(&hp, src, dst);
}
#[inline]
fn high_shelf_nl(
    last: &mut f32,
    coef: f32,
    gain: &B,
    invlevel: f32,
    level: f32,
    src: &B,
    dst: &mut B,
) {
    let mut hp = Z;
    onepole_hp(last, coef, src, &mut hp);
    mul_in(&mut hp, gain);
    let t = hp;
    clip_inv_sinh_il(invlevel, level, &t, &mut hp);
    sum2_to(&hp, src, dst);
}
#[inline]
fn low_shelf_nl(
    last: &mut f32,
    coef: f32,
    gain: &B,
    invlevel: f32,
    level: f32,
    src: &B,
    dst: &mut B,
) {
    let mut lp = Z;
    onepole_lp(last, coef, src, &mut lp);
    mul_in(&mut lp, gain);
    let t = lp;
    clip_inv_sinh_il(invlevel, level, &t, &mut lp);
    sum2_to(&lp, src, dst);
}
fn shelf_gain(
    last: &mut f32,
    coef: f32,
    pre: &B,
    postdistgain: &B,
    post: &B,
    dstsq: &mut B,
    dstcb: &mut B,
) {
    let mut a = Z;
    let mut b = Z;
    mul_to(pre, postdistgain, &mut a);
    mul_s_in(&mut a, 6.0);
    blockabs_in(&mut a);
    mul_s_to(post, 6.0, &mut b);
    blockabs_in(&mut b);
    minus2_in(&mut b, &a);
    onepole_lp(last, coef, &b, &mut a);
    blockabs_in(&mut a);
    for x in a.iter_mut() {
        *x += 1.0;
    }
    for i in 0..BS {
        a[i] = (1.0 / a[i] as f64) as f32;
        dstsq[i] = a[i] * a[i];
        dstcb[i] = dstsq[i] * a[i];
    }
}

#[derive(Clone, Copy, Default)]
#[allow(dead_code)]
struct Coefs {
    c0: f32,
    c10: f32,
    c20: f32,
    c30: f32,
    c50: f32,
    c70: f32,
    c99: f32,
    c100: f32,
    c160: f32,
    c200: f32,
    c500: f32,
    c700: f32,
    c900: f32,
    c1000: f32,
    c1200: f32,
    c1280: f32,
    c1300: f32,
    c2000: f32,
    c3000: f32,
    c4000: f32,
    c4690: f32,
    c6000: f32,
    c8000: f32,
    c11000: f32,
    c22000: f32,
}

pub struct BonsaiEffect {
    last: [f32; 102],
    sr: f32,
    c: Coefs,
    ringout: i32,
    needs_init: bool,
}

impl BonsaiEffect {
    pub fn new(_s: &Storage) -> Self {
        BonsaiEffect {
            last: [0.0; 102],
            sr: 0.0,
            c: Coefs::default(),
            ringout: 10000000,
            needs_init: false,
        }
    }

    fn initialize(&mut self, s: &Storage) {
        self.last = [0.0; 102];
        self.sr = s.samplerate as f64 as f32;
        let sr = self.sr;
        let a = |f: f32| freq_sr_to_alpha_reaktor(f, sr);
        self.c = Coefs {
            c0: a(0.0),
            c10: a(10.0),
            c20: a(20.0),
            c30: a(30.0),
            c50: a(50.0),
            c70: a(70.0),
            c99: a(99.0),
            c100: a(100.0),
            c160: a(160.0),
            c200: a(200.0),
            c500: a(500.0),
            c700: a(700.0),
            c900: a(900.0),
            c1000: a(1000.0),
            c1200: a(1200.0),
            c1280: a(1280.0),
            c1300: a(1300.0),
            c2000: a(2000.0),
            c3000: a(3000.0),
            c4000: a(3000.0), // sic (upstream)
            c4690: a(4690.0),
            c6000: a(6000.0),
            c8000: a(8000.0),
            c11000: a(11000.0),
            c22000: a(22000.0),
        };
        self.last[60] = 1.0;
        self.last[61] = 2.0;
        self.needs_init = false;
    }

    fn tilt1_pre(c: &Coefs, l1: &mut f32, l2: &mut f32, src: &B, dst: &mut B) {
        let mut hp = Z;
        let mut lp = Z;
        let amp_db13_5 = 4.7315127124153629629634297f64 as f32;
        let amp_mdbm1_7 = -0.8222426472597752553172857f64 as f32;
        onepole_hp(l1, c.c4690, src, &mut hp);
        onepole_lp(l2, c.c1280, src, &mut lp);
        mul_s_in(&mut hp, amp_db13_5);
        mul_s_in(&mut lp, amp_mdbm1_7);
        sum3_to(&hp, &lp, src, dst);
    }
    fn tilt1_post(c: &Coefs, l1: &mut f32, l2: &mut f32, src: &B, dst: &mut B) {
        let mut hp = Z;
        let mut lp = Z;
        let amp_db13_5 = 4.7315127124153629629634297f64 as f32;
        let amp_mdbm1_4 = -0.8511380359115372899247841f64 as f32;
        onepole_hp(l1, c.c160, src, &mut hp);
        onepole_lp(l2, c.c99, src, &mut lp);
        mul_s_in(&mut hp, amp_mdbm1_4);
        mul_s_in(&mut lp, amp_db13_5);
        sum3_to(&hp, &lp, src, dst);
    }
    fn tilt4_pre(c: &Coefs, l: &mut [f32], src: &B, dst: &mut B) {
        let (mut hp, mut lp6, mut lp10, mut lp3, mut mid) = (Z, Z, Z, Z, Z);
        onepole_hp(&mut l[0], c.c11000, src, &mut hp);
        onepole_lp(&mut l[1], c.c6000, src, &mut lp6);
        mul_s_in(&mut hp, 7.94328262212024352979393793341f64 as f32);
        mul_s_in(&mut lp6, -0.17782793587577652847030553f64 as f32);
        sum3_to(&hp, &lp6, src, &mut mid);
        onepole_lp(&mut l[2], c.c10, &mid, &mut lp10);
        onepole_lp(&mut l[3], c.c3000, &mid, &mut lp3);
        mul_s_in(&mut lp3, -0.707945780301058559381685957f64 as f32);
        sum3_to(&lp10, &lp3, &mid, dst);
        mul_s_in(dst, 1.41253755276956870805933956974f64 as f32);
    }
    fn tilt4_post(c: &Coefs, l: &mut [f32], src: &B, dst: &mut B) {
        let (mut hp, mut lp7, mut lp70, mut lp9, mut mid) = (Z, Z, Z, Z, Z);
        onepole_hp(&mut l[0], c.c1300, src, &mut hp);
        onepole_lp(&mut l[1], c.c700, src, &mut lp7);
        mul_s_in(&mut hp, -0.91727593406718168170484262f64 as f32);
        mul_s_in(&mut lp7, 0.251188637356033168493284101146f64 as f32);
        sum3_to(&hp, &lp7, src, &mut mid);
        onepole_lp(&mut l[2], c.c70, &mid, &mut lp70);
        onepole_lp(&mut l[3], c.c900, &mid, &mut lp9);
        mul_s_in(&mut lp70, -3.1622777209631984827047496111f64 as f32);
        mul_s_in(&mut lp9, 2.818382980029549413790645436973f64 as f32);
        sum3_to(&lp70, &lp9, &mid, dst);
        mul_s_in(dst, 0.707945780301058559381685957f64 as f32);
    }

    #[allow(clippy::too_many_arguments)]
    fn tape_sat(
        &mut self,
        s: &Storage,
        lm: usize,
        sat: f32,
        mode: i32,
        bias_filter: i32,
        src_l: &B,
        src_r: &B,
        dst_l: &mut B,
        dst_r: &mut B,
    ) {
        let c = self.c;
        let last = &mut self.last;
        let (mut a, mut b, mut cc) = (Z, Z, Z);
        let (mut ssl, mut ssr) = (Z, Z);
        let (mut sg2, mut sg3) = (Z, Z);
        let sat_invsq = invsq(sat);
        let mut sat_halfsq_db = Z;
        let hs = (0.5 * ((sat * sat + sat) as f64)) as f32;
        onepole_lp_const(
            &mut last[lm + 1],
            c.c20,
            s.db_to_linear(rerange01(hs, 0.5, 3.0)),
            &mut sat_halfsq_db,
        );
        let mut level = Z;
        onepole_lp_const(
            &mut last[lm + 2],
            c.c20,
            rerange01(sat_invsq, 0.15, 0.025),
            &mut level,
        );
        let mut pregain = Z;
        onepole_lp_const(
            &mut last[lm + 3],
            c.c20,
            s.db_to_linear(rerange01(sat, 0.0, 12.0)),
            &mut pregain,
        );
        mul_to(src_l, &pregain, &mut ssl);
        mul_to(src_r, &pregain, &mut ssr);
        if bias_filter == 1 {
            Self::tilt4_pre(&c, &mut last[lm + 4..lm + 8], &ssl, &mut a);
            Self::tilt4_pre(&c, &mut last[lm + 8..lm + 12], &ssr, &mut b);
        } else {
            let (x, y) = last.split_at_mut(lm + 5);
            Self::tilt1_pre(&c, &mut x[lm + 4], &mut y[0], &ssl, &mut a);
            let (x, y) = last.split_at_mut(lm + 9);
            Self::tilt1_pre(&c, &mut x[lm + 8], &mut y[0], &ssr, &mut b);
        }
        let (ta, tb) = (a, b);
        match mode {
            BDM_INV_SINH => {
                clip_inv_sinh_arr(&level, &ta, &mut a);
                clip_inv_sinh_arr(&level, &tb, &mut b);
            }
            BDM_TANH_APPROX_FOLDBACK => {
                clip_tanh_foldback_arr(&level, &ta, &mut a);
                clip_tanh_foldback_arr(&level, &tb, &mut b);
            }
            BDM_SINE => {
                clip_sine_tanh_arr(&level, &ta, &mut a);
                clip_sine_tanh_arr(&level, &tb, &mut b);
            }
            _ => {
                clip_tanh78_arr(&level, &ta, &mut a);
                clip_tanh78_arr(&level, &tb, &mut b);
            }
        }
        if bias_filter == 1 {
            let tb = b;
            Self::tilt4_post(&c, &mut last[lm + 12..lm + 16], &tb, &mut cc); // R
            Self::tilt4_post(&c, &mut last[lm + 16..lm + 20], &a, &mut b); // L
        } else {
            let tb = b;
            let (x, y) = last.split_at_mut(lm + 13);
            Self::tilt1_post(&c, &mut x[lm + 12], &mut y[0], &tb, &mut cc);
            let (x, y) = last.split_at_mut(lm + 17);
            Self::tilt1_post(&c, &mut x[lm + 16], &mut y[0], &a, &mut b);
        }
        mul_in(&mut b, &sat_halfsq_db);
        let t = b;
        clip_inv_sinh_il(10.0, 0.1, &t, &mut b);
        shelf_gain(
            &mut last[lm + 20],
            c.c20,
            &ssl,
            &sat_halfsq_db,
            &b,
            &mut sg2,
            &mut sg3,
        );
        high_shelf_arr(&mut last[lm + 21], c.c4000, &sg2, &b, &mut a);
        high_shelf_arr(&mut last[lm + 22], c.c8000, &sg3, &a, dst_l);
        mul_in(&mut cc, &sat_halfsq_db);
        let t = cc;
        clip_inv_sinh_il(10.0, 0.1, &t, &mut cc);
        shelf_gain(
            &mut last[lm + 23],
            c.c20,
            &ssr,
            &sat_halfsq_db,
            &cc,
            &mut sg2,
            &mut sg3,
        );
        high_shelf_arr(&mut last[lm + 24], c.c4000, &sg2, &cc, &mut b);
        high_shelf_arr(&mut last[lm + 25], c.c8000, &sg3, &b, dst_r);
    }

    /// One channel of the bass-boost network (`last` offsets relative to `o`).
    #[allow(clippy::too_many_arguments)]
    fn bass_chain(
        c: &Coefs,
        last: &mut [f32; 102],
        o: [usize; 11],
        src: &B,
        lerp1: &B,
        lerp3: &B,
        lerp4: &B,
        lerp5: &B,
        lerp6: &B,
        lerp2: &B,
        boost: &B,
        dst: &mut B,
    ) {
        let (mut a, mut b, mut reused, mut br1, mut br2, mut br3) = (Z, Z, Z, Z, Z, Z);
        onepole_hp(&mut last[o[0]], c.c20, src, &mut a);
        onepole_lp(&mut last[o[1]], c.c50, &a, &mut b);
        let t = b;
        clip_tanh78_arr(lerp1, &t, &mut b);
        onepole_lp(&mut last[o[2]], c.c50, &b, &mut a);
        mul_s_to(&a, 20.0, &mut br1);
        onepole_hp(&mut last[o[3]], c.c30, src, &mut a);
        onepole_lp(&mut last[o[4]], c.c200, &a, &mut b);
        onepole_lp(&mut last[o[5]], c.c200, &b, &mut reused);
        mul_s_to(&reused, 5.0, &mut br2);
        mul_to(&reused, lerp2, &mut a);
        clampbi(0.01, &reused, &mut a);
        onepole_hp(&mut last[o[6]], c.c200, &a, &mut br3);
        mul_in(&mut br3, lerp3);
        mul_to(&reused, lerp4, &mut b);
        let t = b;
        clip_tanh78_arr(lerp5, &t, &mut b);
        onepole_lp(&mut last[o[7]], c.c200, &b, &mut a);
        mul_s_in(&mut a, 2.0);
        sum2_to(&br3, &a, &mut b);
        onepole_hp(&mut last[o[8]], c.c30, &b, &mut a);
        sum3_to(&br1, &br2, &a, &mut b);
        mul_s_in(&mut b, 0.16666666666666666666666f64 as f32);
        onepole_lp(&mut last[o[9]], c.c500, &b, &mut a);
        mul_in(&mut a, boost);
        let t = a;
        clip_inv_sinh_arr(lerp6, &t, &mut a);
        onepole_lp(&mut last[o[10]], c.c500, &a, dst);
    }

    #[allow(clippy::too_many_arguments)]
    fn bass_boost(
        &mut self,
        lm: usize,
        deform: i32,
        boost: f32,
        dist: f32,
        src_l: &B,
        src_r: &B,
        dst_l: &mut B,
        dst_r: &mut B,
    ) {
        let c = self.c;
        let last = &mut self.last;
        let dist01 = (dist as f64 * 0.3333333333333333333333333) as f32;
        let distsq = dist * dist;
        let distinvsq = invsq(dist01);
        let (mut l1, mut l2, mut l3, mut l4, mut l5, mut l6, mut bb) = (Z, Z, Z, Z, Z, Z, Z);
        onepole_lp_const(
            &mut last[lm],
            c.c20,
            rerange01(distinvsq, 0.025, 0.01),
            &mut l1,
        );
        onepole_lp_const(
            &mut last[lm + 1],
            c.c20,
            rerange01(distsq, 0.125, 1.0),
            &mut l2,
        );
        onepole_lp_const(
            &mut last[lm + 2],
            c.c20,
            rerange01(distsq, 0.5, 10.0),
            &mut l3,
        );
        onepole_lp_const(
            &mut last[lm + 3],
            c.c20,
            rerange01(distsq, 1.0, 5.0),
            &mut l4,
        );
        onepole_lp_const(
            &mut last[lm + 4],
            c.c20,
            rerange01(dist01, 0.075, 0.025),
            &mut l5,
        );
        onepole_lp_const(
            &mut last[lm + 5],
            c.c20,
            rerange01(dist01, 0.1, 0.075),
            &mut l6,
        );
        onepole_lp_const(&mut last[lm + 6], c.c20, boost, &mut bb);
        let mut bufc = Z;
        if deform == 1 {
            sum2_to(src_l, src_r, &mut bufc);
            mul_s_in(&mut bufc, 0.5);
        } else {
            sum2_in(&mut bufc, src_l);
        }
        let ol = [
            lm + 7,
            lm + 8,
            lm + 9,
            lm + 10,
            lm + 11,
            lm + 12,
            lm + 13,
            lm + 14,
            lm + 15,
            lm + 16,
            lm + 17,
        ];
        Self::bass_chain(
            &c, last, ol, &bufc, &l1, &l3, &l4, &l5, &l6, &l2, &bb, dst_l,
        );
        if deform == 1 {
            // dst_r was never written in this mode upstream (zero-initialised buffer)
            *dst_r = Z;
            sum2_in(dst_r, src_r);
            sum2_in(dst_l, src_l);
        } else {
            sum2_in(dst_l, src_l);
            let or = [
                lm + 18,
                lm + 19,
                lm + 20,
                lm + 21,
                lm + 22,
                lm + 23,
                lm + 24,
                lm + 25,
                lm + 26,
                lm + 27,
                lm + 28,
            ];
            Self::bass_chain(
                &c, last, or, src_r, &l1, &l3, &l4, &l5, &l6, &l2, &bb, dst_r,
            );
            sum2_in(dst_r, src_r);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn noise_channel(
        c: &Coefs,
        last: &mut [f32; 102],
        lm: usize,
        sens_lp_scale: &B,
        sens_lp_coef: &B,
        threshold: &B,
        sr_scaled: f32,
        src: &B,
        noise: &B,
        dst: &mut B,
    ) {
        let (mut a, mut b, mut cc, mut nf) = (Z, Z, Z, Z);
        clampbi(1.0, noise, &mut a);
        onepole_lp(&mut last[lm], c.c1000, &a, &mut nf);
        onepole_lp(&mut last[lm + 1], c.c50, &a, &mut b);
        onepole_lp(&mut last[lm + 2], c.c50, &b, &mut cc);
        onepole_lp(&mut last[lm + 3], c.c50, src, &mut a);
        sum3_to(src, &a, &cc, &mut b);
        onepole_lp(&mut last[lm + 4], c.c1000, &b, &mut a);
        unit_delay(&mut last[lm + 5], &a, &mut cc);
        minus2_to(&a, &cc, &mut b);
        mul_s_to(&b, sr_scaled, &mut cc);
        blockabs_to(&cc, &mut b);
        minus2_in(&mut b, threshold);
        for x in b.iter_mut() {
            *x = fmax(*x, 0.0);
        }
        for x in b.iter_mut() {
            *x = *x * *x;
        }
        mul_in(&mut b, sens_lp_scale);
        onepole_lp_arr(&mut last[lm + 6], sens_lp_coef, &b, &mut a);
        mul_to(&a, &nf, &mut b);
        onepole_hp(&mut last[lm + 7], c.c500, &b, dst);
    }

    #[allow(clippy::too_many_arguments)]
    fn tape_noise(
        &mut self,
        s: &Storage,
        lm: usize,
        sens: f32,
        gain: f32,
        src_l: &B,
        src_r: &B,
        dst_l: &mut B,
        dst_r: &mut B,
    ) {
        let c = self.c;
        let last = &mut self.last;
        let (mut a, mut b, mut nl, mut nr) = (Z, Z, Z, Z);
        noise(&mut last[lm], &mut a);
        noise(&mut last[lm + 1], &mut b);
        mul_s_in(&mut b, 0.5);
        sum2_to(&a, &b, &mut nl);
        minus2_to(&a, &b, &mut nr);
        let mut gain_adj = Z;
        onepole_lp_const(
            &mut last[lm + 2],
            c.c20,
            (gain as f64 * 0.25) as f32,
            &mut gain_adj,
        );
        let sens_isq = invsq(sens);
        let mut sens_lp_coef = Z;
        onepole_lp_const(
            &mut last[lm + 3],
            c.c20,
            rerange01(sens_isq, c.c500, c.c50),
            &mut sens_lp_coef,
        );
        let mut threshold = Z;
        onepole_lp_const(
            &mut last[lm + 4],
            c.c20,
            rerange01(sens_isq, 0.125, 0.0),
            &mut threshold,
        );
        let sr_scaled = (0.001 * s.samplerate as f64) as f32;
        let mut sens_lp_scale = Z;
        onepole_lp_const(
            &mut last[lm + 5],
            c.c20,
            rerange01(sens, 100.0, 50.0),
            &mut sens_lp_scale,
        );
        Self::noise_channel(
            &c,
            last,
            lm + 6,
            &sens_lp_scale,
            &sens_lp_coef,
            &threshold,
            sr_scaled,
            src_l,
            &nl,
            &mut a,
        );
        mul_in(&mut a, &gain_adj);
        let t = a;
        clip_tanh78_il(10.0, 0.1, &t, &mut a);
        onepole_lp(&mut last[lm + 14], c.c2000, &a, &mut b);
        sum2_to(src_l, &b, dst_l);
        Self::noise_channel(
            &c,
            last,
            lm + 15,
            &sens_lp_scale,
            &sens_lp_coef,
            &threshold,
            sr_scaled,
            src_r,
            &nr,
            &mut b,
        );
        mul_in(&mut b, &gain_adj);
        let t = b;
        clip_tanh78_il(10.0, 0.1, &t, &mut b);
        onepole_lp(&mut last[lm + 23], c.c2000, &b, &mut a);
        sum2_to(src_r, &a, dst_r);
    }

    #[allow(clippy::too_many_arguments)]
    fn age(
        &mut self,
        s: &Storage,
        lm: usize,
        dull: f32,
        src_l: &B,
        src_r: &B,
        dst_l: &mut B,
        dst_r: &mut B,
    ) {
        let c = self.c;
        let last = &mut self.last;
        let (mut a, mut b) = (Z, Z);
        let dull_sq = dull * dull;
        let dull_isq = invsq(dull);
        let mut gain = Z;
        onepole_lp_const(
            &mut last[lm],
            c.c20,
            s.db_to_linear(rerange01(dull_isq, -36.0, 3.0)),
            &mut gain,
        );
        let mut gain_inv = Z;
        for i in 0..BS {
            gain_inv[i] = -gain[i];
        }
        let mut coef_highcut = Z;
        onepole_lp_const(
            &mut last[lm + 1],
            c.c20,
            freq_sr_to_alpha_reaktor(
                rerange01(dull_isq, 20000.0, 2000.0),
                s.samplerate as f64 as f32,
            ),
            &mut coef_highcut,
        );
        let mut coef_lowcut = Z;
        onepole_lp_const(
            &mut last[lm + 2],
            c.c20,
            rerange01(dull_sq, c.c0, c.c100),
            &mut coef_lowcut,
        );
        let mut cliplevel = Z;
        onepole_lp_const(
            &mut last[lm + 3],
            c.c20,
            rerange01(dull_isq, 0.25, 0.075),
            &mut cliplevel,
        );
        for (ch, (src, dst)) in [(src_l, &mut *dst_l), (src_r, &mut *dst_r)]
            .into_iter()
            .enumerate()
        {
            let o = lm + 4 + ch * 6;
            high_shelf_nl(&mut last[o], c.c3000, &gain_inv, 50.0, 0.02, src, &mut a);
            high_shelf_nl(&mut last[o + 1], c.c2000, &gain, 20.0, 0.05, &a, &mut b);
            low_shelf_nl(
                &mut last[o + 2],
                c.c700,
                &gain_inv,
                13.33333333333333333f64 as f32,
                0.075,
                &b,
                &mut a,
            );
            low_shelf_nl(&mut last[o + 3], c.c1200, &gain, 25.0, 0.04, &a, &mut b);
            onepole_lp_arr(&mut last[o + 4], &coef_highcut, &b, &mut a);
            onepole_hp_arr(&mut last[o + 5], &coef_lowcut, &a, &mut b);
            clip_tanh78_arr(&cliplevel, &b, dst);
        }
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        let c = self.c;
        let (mut gain_in, mut gain_out, mut mix_val) = (Z, Z, Z);
        onepole_lp_const(
            &mut self.last[0],
            c.c20,
            s.db_to_linear(v.fx(B_GAIN_IN) - 24.0),
            &mut gain_in,
        );
        onepole_lp_const(
            &mut self.last[1],
            c.c20,
            s.db_to_linear(v.fx(B_GAIN_OUT) + 20.0),
            &mut gain_out,
        );
        onepole_lp_const(&mut self.last[2], c.c20, v.f(B_MIX), &mut mix_val);
        let (mut sl, mut sr_, mut hpl, mut hpr) = (Z, Z, Z, Z);
        let (mut bl, mut br, mut satl, mut satr) = (Z, Z, Z, Z);
        let (mut nl, mut nr, mut al, mut ar, mut ol, mut or) = (Z, Z, Z, Z, Z, Z);
        mul_to(data_l, &gain_in, &mut sl);
        mul_to(data_r, &gain_in, &mut sr_);
        onepole_hp(&mut self.last[3], c.c10, &sl, &mut hpl);
        onepole_hp(&mut self.last[4], c.c10, &sr_, &mut hpr);
        self.bass_boost(
            5,
            v.deform(B_BASS_BOOST),
            s.db_to_linear(v.fx(B_BASS_BOOST)),
            v.f(B_BASS_DISTORT) * 3.0,
            &hpl,
            &hpr,
            &mut bl,
            &mut br,
        );
        self.tape_sat(
            s,
            34,
            v.f(B_TAPE_SAT).clamp(0.0, 1.0),
            v.i(B_TAPE_DIST_MODE),
            v.i(B_TAPE_BIAS_MODE),
            &bl,
            &br,
            &mut satl,
            &mut satr,
        );
        self.tape_noise(
            s,
            60,
            v.f(B_NOISE_SENSITIVITY),
            s.db_to_linear(v.f(B_NOISE_GAIN)),
            &satl,
            &satr,
            &mut nl,
            &mut nr,
        );
        self.age(s, 84, v.f(B_DULL), &nl, &nr, &mut al, &mut ar);
        onepole_hp(&mut self.last[100], c.c10, &al, &mut ol);
        onepole_hp(&mut self.last[101], c.c10, &ar, &mut or);
        mul_in(&mut ol, &gain_out);
        mul_in(&mut or, &gain_out);
        for i in 0..BS {
            data_l[i] = (ol[i] - data_l[i]) * mix_val[i] + data_l[i];
            data_r[i] = (or[i] - data_r[i]) * mix_val[i] + data_r[i];
        }
    }
}

/// `fasttanh` is re-exported for callers that want Bonsai's `clip_tanh76`.
#[inline]
pub fn clip_tanh76(x: f32) -> f32 {
    fasttanh(x)
}

impl EffectStatics for BonsaiEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type_keep_label(&mut p[B_GAIN_IN], Ct::decibel_narrow);
        set_type_keep_label(&mut p[B_BASS_BOOST], Ct::bonsai_bass_boost);
        set_type_keep_label(&mut p[B_BASS_DISTORT], Ct::percent);
        set_type_keep_label(&mut p[B_TAPE_BIAS_MODE], Ct::bonsai_sat_filter);
        set_type_keep_label(&mut p[B_TAPE_DIST_MODE], Ct::bonsai_sat_mode);
        set_type_keep_label(&mut p[B_TAPE_SAT], Ct::percent);
        set_type_keep_label(&mut p[B_NOISE_SENSITIVITY], Ct::percent);
        set_type_keep_label(&mut p[B_NOISE_GAIN], Ct::decibel_narrow);
        set_type_keep_label(&mut p[B_DULL], Ct::percent);
        set_type_keep_label(&mut p[B_GAIN_OUT], Ct::decibel_narrow);
        set_type_keep_label(&mut p[B_MIX], Ct::percent);
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        adapter_init_default_values(p, &PMD);
    }
}

impl Effect for BonsaiEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.initialize(ctx.storage);
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        if self.needs_init {
            self.initialize(ctx.storage);
        }
        let v = Vals::from_ctx(ctx);
        self.process_block(ctx.storage, &v, l, r);
    }
    fn suspend(&mut self) {
        self.needs_init = true;
    }
    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.initialize(ctx.storage);
    }
    fn get_ringout_decay(&self) -> i32 {
        -1
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
