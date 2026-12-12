// SPDX-License-Identifier: GPL-3.0-or-later
//! Operator kernels and the 32 DX7 algorithms.
//!
//! * `Modern` — MSFA `fm_core.cc` / `fm_op_kernel.cc` (Copyright 2012 Google Inc., Apache-2.0).
//! * `MarkI`  — Dexed `EngineMkI.cpp` (Copyright 2014 Pascal Gauthier, GPL-3): log-sin/exp
//!   tables with the 14-bit envelope path and DX7 two/three-operator feedback loops.
//! * `Opl`    — Dexed `EngineOpl.cpp` (Copyright 2014 Pascal Gauthier, GPL-3).

use crate::tables::{Tables, LG_N, N};

#[derive(Clone, Copy, Debug, Default)]
pub struct OpParams {
    pub level_in: i32,
    pub gain_out: i32,
    pub freq: i32,
    pub phase: i32,
}

/// Engine flavour, matching Dexed's "Engine" switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineKind {
    Modern = 0,
    MarkI = 1,
    Opl = 2,
}

impl EngineKind {
    pub fn from_index(i: u32) -> Self {
        match i {
            1 => EngineKind::MarkI,
            2 => EngineKind::Opl,
            _ => EngineKind::Modern,
        }
    }
}

const OUT_BUS_ADD: u8 = 1 << 2;

/// Per operator (index 0 = OP6 ... 5 = OP1): bits 0-1 out bus, bit 2 add, bits 4-5 in bus,
/// 0xc0 = feedback source and sink.
pub const ALGORITHMS: [[u8; 6]; 32] = [
    [0xc1, 0x11, 0x11, 0x14, 0x01, 0x14], // 1
    [0x01, 0x11, 0x11, 0x14, 0xc1, 0x14], // 2
    [0xc1, 0x11, 0x14, 0x01, 0x11, 0x14], // 3
    [0xc1, 0x11, 0x94, 0x01, 0x11, 0x14], // 4
    [0xc1, 0x14, 0x01, 0x14, 0x01, 0x14], // 5
    [0xc1, 0x94, 0x01, 0x14, 0x01, 0x14], // 6
    [0xc1, 0x11, 0x05, 0x14, 0x01, 0x14], // 7
    [0x01, 0x11, 0xc5, 0x14, 0x01, 0x14], // 8
    [0x01, 0x11, 0x05, 0x14, 0xc1, 0x14], // 9
    [0x01, 0x05, 0x14, 0xc1, 0x11, 0x14], // 10
    [0xc1, 0x05, 0x14, 0x01, 0x11, 0x14], // 11
    [0x01, 0x05, 0x05, 0x14, 0xc1, 0x14], // 12
    [0xc1, 0x05, 0x05, 0x14, 0x01, 0x14], // 13
    [0xc1, 0x05, 0x11, 0x14, 0x01, 0x14], // 14
    [0x01, 0x05, 0x11, 0x14, 0xc1, 0x14], // 15
    [0xc1, 0x11, 0x02, 0x25, 0x05, 0x14], // 16
    [0x01, 0x11, 0x02, 0x25, 0xc5, 0x14], // 17
    [0x01, 0x11, 0x11, 0xc5, 0x05, 0x14], // 18
    [0xc1, 0x14, 0x14, 0x01, 0x11, 0x14], // 19
    [0x01, 0x05, 0x14, 0xc1, 0x14, 0x14], // 20
    [0x01, 0x14, 0x14, 0xc1, 0x14, 0x14], // 21
    [0xc1, 0x14, 0x14, 0x14, 0x01, 0x14], // 22
    [0xc1, 0x14, 0x14, 0x01, 0x14, 0x04], // 23
    [0xc1, 0x14, 0x14, 0x14, 0x04, 0x04], // 24
    [0xc1, 0x14, 0x14, 0x04, 0x04, 0x04], // 25
    [0xc1, 0x05, 0x14, 0x01, 0x14, 0x04], // 26
    [0x01, 0x05, 0x14, 0xc1, 0x14, 0x04], // 27
    [0x04, 0xc1, 0x11, 0x14, 0x01, 0x14], // 28
    [0xc1, 0x14, 0x01, 0x14, 0x04, 0x04], // 29
    [0x04, 0xc1, 0x11, 0x14, 0x04, 0x04], // 30
    [0xc1, 0x14, 0x04, 0x04, 0x04, 0x04], // 31
    [0xc4, 0x04, 0x04, 0x04, 0x04, 0x04], // 32
];

#[inline]
pub fn is_carrier(algorithm: usize, op: usize) -> bool {
    ALGORITHMS[algorithm & 31][op] & OUT_BUS_ADD != 0
}

/// Three scratch buses: 0 = voice output, 1 and 2 = modulation buses.
pub type Buses = [[i32; N]; 3];

trait Osc {
    fn y(t: &Tables, phase: i32, gain: i32) -> i32;
}

struct ModernOsc;
impl Osc for ModernOsc {
    #[inline(always)]
    fn y(t: &Tables, phase: i32, gain: i32) -> i32 {
        ((t.sin(phase) as i64 * gain as i64) >> 24) as i32
    }
}

const ENV_MAX: i32 = 1 << 14;

#[inline(always)]
fn mki_sinlog(t: &Tables, phi: u16) -> u16 {
    let idx = (phi & 0x3FF) as usize;
    match phi & 0xC00 {
        0x000 => t.mki_sinlog[idx],
        0x400 => t.mki_sinlog[idx ^ 0x3FF],
        0x800 => t.mki_sinlog[idx] | 0x8000,
        _ => t.mki_sinlog[idx ^ 0x3FF] | 0x8000,
    }
}

struct MkiOsc;
impl Osc for MkiOsc {
    #[inline(always)]
    fn y(t: &Tables, phase: i32, env: i32) -> i32 {
        let mut exp_val = mki_sinlog(t, (phase >> 12) as u16).wrapping_add(env as u16);
        let signed = exp_val & 0x8000 != 0;
        exp_val &= 0x7FFF;
        let mut result = 4096u32 + t.mki_sinexp[((exp_val & 0x3FF) ^ 0x3FF) as usize] as u32;
        let sh = (exp_val >> 10) as u32;
        result = if sh >= 31 { 0 } else { result >> sh };
        if signed {
            (-(result as i32) - 1) << 13
        } else {
            (result as i32) << 13
        }
    }
}

const OPL_SINLOG: [u16; 256] = [
    2137, 1731, 1543, 1419, 1326, 1252, 1190, 1137, 1091, 1050, 1013, 979, 949, 920, 894, 869, 846, 825, 804, 785,
    767, 749, 732, 717, 701, 687, 672, 659, 646, 633, 621, 609, 598, 587, 576, 566, 556, 546, 536, 527, 518, 509,
    501, 492, 484, 476, 468, 461, 453, 446, 439, 432, 425, 418, 411, 405, 399, 392, 386, 380, 375, 369, 363, 358,
    352, 347, 341, 336, 331, 326, 321, 316, 311, 307, 302, 297, 293, 289, 284, 280, 276, 271, 267, 263, 259, 255,
    251, 248, 244, 240, 236, 233, 229, 226, 222, 219, 215, 212, 209, 205, 202, 199, 196, 193, 190, 187, 184, 181,
    178, 175, 172, 169, 167, 164, 161, 159, 156, 153, 151, 148, 146, 143, 141, 138, 136, 134, 131, 129, 127, 125,
    122, 120, 118, 116, 114, 112, 110, 108, 106, 104, 102, 100, 98, 96, 94, 92, 91, 89, 87, 85, 83, 82, 80, 78,
    77, 75, 74, 72, 70, 69, 67, 66, 64, 63, 62, 60, 59, 57, 56, 55, 53, 52, 51, 49, 48, 47, 46, 45, 43, 42, 41,
    40, 39, 38, 37, 36, 35, 34, 33, 32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 23, 22, 21, 20, 20, 19, 18, 17, 17,
    16, 15, 15, 14, 13, 13, 12, 12, 11, 10, 10, 9, 9, 8, 8, 7, 7, 7, 6, 6, 5, 5, 5, 4, 4, 4, 3, 3, 3, 2, 2, 2, 2,
    1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0,
];

const OPL_SINEXP: [u16; 256] = [
    0, 3, 6, 8, 11, 14, 17, 20, 22, 25, 28, 31, 34, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 69, 72, 75, 78,
    81, 84, 87, 90, 93, 96, 99, 102, 105, 108, 111, 114, 117, 120, 123, 126, 130, 133, 136, 139, 142, 145, 148,
    152, 155, 158, 161, 164, 168, 171, 174, 177, 181, 184, 187, 190, 194, 197, 200, 204, 207, 210, 214, 217, 220,
    224, 227, 231, 234, 237, 241, 244, 248, 251, 255, 258, 262, 265, 268, 272, 276, 279, 283, 286, 290, 293, 297,
    300, 304, 308, 311, 315, 318, 322, 326, 329, 333, 337, 340, 344, 348, 352, 355, 359, 363, 367, 370, 374, 378,
    382, 385, 389, 393, 397, 401, 405, 409, 412, 416, 420, 424, 428, 432, 436, 440, 444, 448, 452, 456, 460, 464,
    468, 472, 476, 480, 484, 488, 492, 496, 501, 505, 509, 513, 517, 521, 526, 530, 534, 538, 542, 547, 551, 555,
    560, 564, 568, 572, 577, 581, 585, 590, 594, 599, 603, 607, 612, 616, 621, 625, 630, 634, 639, 643, 648, 652,
    657, 661, 666, 670, 675, 680, 684, 689, 693, 698, 703, 708, 712, 717, 722, 726, 731, 736, 741, 745, 750, 755,
    760, 765, 770, 774, 779, 784, 789, 794, 799, 804, 809, 814, 819, 824, 829, 834, 839, 844, 849, 854, 859, 864,
    869, 874, 880, 885, 890, 895, 900, 906, 911, 916, 921, 927, 932, 937, 942, 948, 953, 959, 964, 969, 975, 980,
    986, 991, 996, 1002, 1007, 1013, 1018,
];

struct OplOsc;
impl Osc for OplOsc {
    #[inline(always)]
    fn y(_t: &Tables, phase: i32, env: i32) -> i32 {
        let phi = (phase >> 14) as u16;
        let idx = (phi & 0xff) as usize;
        let sl = match phi & 0x300 {
            0x000 => OPL_SINLOG[idx],
            0x100 => OPL_SINLOG[idx ^ 0xFF],
            0x200 => OPL_SINLOG[idx] | 0x8000,
            _ => OPL_SINLOG[idx ^ 0xFF] | 0x8000,
        };
        let mut exp_val = sl.wrapping_add((env as u16).wrapping_shl(3));
        let signed = exp_val & 0x8000 != 0;
        exp_val &= 0x7FFF;
        let mut result: u32 = 0x0400 + OPL_SINEXP[((exp_val & 0xff) ^ 0xFF) as usize] as u32;
        result <<= 1;
        let sh = (exp_val >> 8) as u32;
        result = if sh >= 31 { 0 } else { result >> sh };
        let y16 = if signed { (-(result as i32) - 1) as i16 } else { result as i16 };
        (y16 as i32) << 14
    }
}

#[inline(always)]
fn dgain(g1: i32, g2: i32) -> i32 {
    (g2.wrapping_sub(g1) + (N as i32 >> 1)) >> LG_N
}

#[inline(always)]
fn k_compute<O: Osc>(t: &Tables, b: &mut Buses, out: usize, inp: usize, p: &OpParams, g1: i32, g2: i32, add: bool) {
    let dg = dgain(g1, g2);
    let mut gain = g1;
    let mut phase = p.phase;
    for i in 0..N {
        gain = gain.wrapping_add(dg);
        let y = O::y(t, phase.wrapping_add(b[inp][i]), gain);
        b[out][i] = if add { b[out][i].wrapping_add(y) } else { y };
        phase = phase.wrapping_add(p.freq);
    }
}

#[inline(always)]
fn k_pure<O: Osc>(t: &Tables, b: &mut Buses, out: usize, p: &OpParams, g1: i32, g2: i32, add: bool) {
    let dg = dgain(g1, g2);
    let mut gain = g1;
    let mut phase = p.phase;
    for i in 0..N {
        gain = gain.wrapping_add(dg);
        let y = O::y(t, phase, gain);
        b[out][i] = if add { b[out][i].wrapping_add(y) } else { y };
        phase = phase.wrapping_add(p.freq);
    }
}

#[inline(always)]
fn k_fb<O: Osc>(t: &Tables, b: &mut Buses, out: usize, p: &OpParams, g1: i32, g2: i32, fb: &mut [i32; 2], shift: i32, add: bool) {
    let dg = dgain(g1, g2);
    let mut gain = g1;
    let mut phase = p.phase;
    let mut y0 = fb[0];
    let mut y = fb[1];
    let sh = (shift + 1).clamp(0, 31) as u32;
    for i in 0..N {
        gain = gain.wrapping_add(dg);
        let scaled = y0.wrapping_add(y) >> sh;
        y0 = y;
        y = O::y(t, phase.wrapping_add(scaled), gain);
        b[out][i] = if add { b[out][i].wrapping_add(y) } else { y };
        phase = phase.wrapping_add(p.freq);
    }
    fb[0] = y0;
    fb[1] = y;
}

/// Render one N-sample block of one voice; carriers add into `b[0]`.
pub fn render(kind: EngineKind, t: &Tables, b: &mut Buses, params: &mut [OpParams; 6], algorithm: usize, fb: &mut [i32; 2], fb_shift: i32) {
    match kind {
        EngineKind::Modern => render_msfa::<ModernOsc>(t, b, params, algorithm, fb, fb_shift, 1120, |p| t.exp2(p.level_in - (14 << 24)), |g| g, |a, b| a >= 1120 || b >= 1120),
        EngineKind::Opl => render_msfa::<OplOsc>(t, b, params, algorithm, fb, fb_shift, 507, |p| 512 - (p.level_in >> 19), |g| if g == 0 { 511 } else { g }, |a, b| a <= 507 || b <= 507),
        EngineKind::MarkI => render_mki(t, b, params, algorithm, fb, fb_shift),
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn render_msfa<O: Osc>(
    t: &Tables,
    b: &mut Buses,
    params: &mut [OpParams; 6],
    algorithm: usize,
    fb: &mut [i32; 2],
    fb_shift: i32,
    _thresh: i32,
    gain2_of: impl Fn(&OpParams) -> i32,
    gain1_of: impl Fn(i32) -> i32,
    audible: impl Fn(i32, i32) -> bool,
) {
    let alg = ALGORITHMS[algorithm & 31];
    let mut has = [true, false, false];
    for op in 0..6 {
        let flags = alg[op];
        let mut add = flags & OUT_BUS_ADD != 0;
        let inbus = ((flags >> 4) & 3) as usize;
        let outbus = (flags & 3) as usize;
        let p = &mut params[op];
        let g1 = gain1_of(p.gain_out);
        let g2 = gain2_of(p);
        p.gain_out = g2;
        if audible(g1, g2) {
            if !has[outbus] {
                add = false;
            }
            if inbus == 0 || !has[inbus] {
                if flags & 0xc0 == 0xc0 && fb_shift < 16 {
                    k_fb::<O>(t, b, outbus, p, g1, g2, fb, fb_shift, add);
                } else {
                    k_pure::<O>(t, b, outbus, p, g1, g2, add);
                }
            } else {
                k_compute::<O>(t, b, outbus, inbus, p, g1, g2, add);
            }
            has[outbus] = true;
        } else if !add {
            has[outbus] = false;
        }
        p.phase = p.phase.wrapping_add(p.freq << LG_N);
    }
}

fn render_mki(t: &Tables, b: &mut Buses, params: &mut [OpParams; 6], algorithm: usize, fb: &mut [i32; 2], fb_shift: i32) {
    const THRESH: i32 = ENV_MAX - 100;
    let algorithm = algorithm & 31;
    let mut alg = ALGORITHMS[algorithm];
    let fb_on = fb_shift < 16;
    if (algorithm == 3 || algorithm == 5) && fb_on {
        alg[0] = 0xc4;
    }
    let mut has = [true, false, false];
    let mut op = 0usize;
    while op < 6 {
        let flags = alg[op];
        let mut add = flags & OUT_BUS_ADD != 0;
        let inbus = ((flags >> 4) & 3) as usize;
        let outbus = (flags & 3) as usize;
        let base_op = op;
        let g1 = if params[op].gain_out == 0 { ENV_MAX - 1 } else { params[op].gain_out };
        let g2 = ENV_MAX - (params[op].level_in >> (28 - 14));
        params[op].gain_out = g2;
        if g1 <= THRESH || g2 <= THRESH {
            if !has[outbus] {
                add = false;
            }
            if inbus == 0 || !has[inbus] {
                if flags & 0xc0 == 0xc0 && fb_on {
                    match algorithm {
                        3 => {
                            mki_fb_chain::<3>(t, b, outbus, params, g1, g2, fb, (fb_shift + 2).min(16));
                            params[1].phase = params[1].phase.wrapping_add(params[1].freq << LG_N);
                            params[2].phase = params[2].phase.wrapping_add(params[2].freq << LG_N);
                            op += 2;
                        }
                        5 => {
                            mki_fb_chain::<2>(t, b, outbus, params, g1, g2, fb, (fb_shift + 2).min(16));
                            params[1].phase = params[1].phase.wrapping_add(params[1].freq << LG_N);
                            op += 1;
                        }
                        31 => k_fb::<MkiOsc>(t, b, outbus, &params[op], g1, g2, fb, (fb_shift + 2).min(16), add),
                        _ => k_fb::<MkiOsc>(t, b, outbus, &params[op], g1, g2, fb, fb_shift, add),
                    }
                } else {
                    k_pure::<MkiOsc>(t, b, outbus, &params[op], g1, g2, add);
                }
            } else {
                k_compute::<MkiOsc>(t, b, outbus, inbus, &params[op], g1, g2, add);
            }
            has[outbus] = true;
        } else if !add {
            has[outbus] = false;
        }
        params[base_op].phase = params[base_op].phase.wrapping_add(params[base_op].freq << LG_N);
        op += 1;
    }
}

/// Dexed `compute_fb2` / `compute_fb3`: a feedback loop running through `K` cascaded
/// operators (DX7 algorithms 4 and 6), output written (not added) to `out`.
#[allow(clippy::too_many_arguments)]
fn mki_fb_chain<const K: usize>(t: &Tables, b: &mut Buses, out: usize, p: &mut [OpParams; 6], g01: i32, g02: i32, fb: &mut [i32; 2], shift: i32) {
    let mut gain = [0i32; K];
    let mut dg = [0i32; K];
    let mut phase = [0i32; K];
    for k in 0..K {
        phase[k] = p[k].phase;
    }
    gain[0] = g01;
    dg[0] = dgain(g01, g02);
    for k in 1..K {
        p[k].gain_out = ENV_MAX - (p[k].level_in >> (28 - 14));
        let start = if p[k].gain_out == 0 { ENV_MAX - 1 } else { p[k].gain_out };
        gain[k] = start;
        dg[k] = p[k].gain_out - start;
    }
    let mut y0 = fb[0];
    let mut y = fb[1];
    let sh = (shift + 1).clamp(0, 31) as u32;
    for i in 0..N {
        let scaled = y0.wrapping_add(y) >> sh;
        gain[0] = gain[0].wrapping_add(dg[0]);
        y0 = y;
        y = MkiOsc::y(t, phase[0].wrapping_add(scaled), gain[0]);
        phase[0] = phase[0].wrapping_add(p[0].freq);
        for k in 1..K {
            gain[k] = gain[k].wrapping_add(dg[k]);
            y = MkiOsc::y(t, phase[k].wrapping_add(y), gain[k]);
            phase[k] = phase[k].wrapping_add(p[k].freq);
        }
        b[out][i] = y;
    }
    fb[0] = y0;
    fb[1] = y;
}
