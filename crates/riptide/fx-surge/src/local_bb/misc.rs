// SPDX-License-Identifier: GPL-3.0-or-later
//! Small helpers ported from Surge `dsp/utilities/DSPUtils.h`, `vembertech/basic_dsp.h`,
//! `Parameter::set_extend_range` (`Parameter.cpp`), and sst-basic-blocks `dsp/MidSide.h`,
//! `dsp/Clippers.h`, `mechanics/block-ops.h`. Copyright the Surge Synth Team; Vember Audio
//! (pre-2018).
// TODO(dedupe): move to core::bb

use symp_riptide_core::consts::BLOCK_SIZE;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::params::Parameter;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[inline]
pub fn clamp1bp(x: f32) -> f32 {
    limit_range(x, -1.0, 1.0)
}
#[inline]
pub fn clamp01(x: f32) -> f32 {
    limit_range(x, 0.0, 1.0)
}
/// Surge `db_to_amp_unbound`.
#[inline]
pub fn db_to_amp_unbound(x: f32) -> f32 {
    2.0f32.powf(x / 18.0).max(0.0)
}

/// sst `encodeMS`: M = (L+R)/2, S = (L-R)/2.
#[inline]
pub fn encode_ms(l: &[f32], r: &[f32], m: &mut [f32], s: &mut [f32]) {
    for i in 0..BLOCK_SIZE {
        m[i] = (l[i] + r[i]) * 0.5;
        s[i] = (l[i] - r[i]) * 0.5;
    }
}
/// sst `decodeMS`: L = M+S, R = M-S.
#[inline]
pub fn decode_ms(m: &[f32], s: &[f32], l: &mut [f32], r: &mut [f32]) {
    for i in 0..BLOCK_SIZE {
        l[i] = m[i] + s[i];
        r[i] = m[i] - s[i];
    }
}

/// sst `softclip_ps` (one lane): clamp to ±1.5, then x - 4/27 x^3.
#[inline]
pub fn softclip(x: f32) -> f32 {
    let x = x.min(1.5).max(-1.5);
    let xx = x * x;
    let t = x * (-4.0f32 / 27.0);
    t * xx + x
}

/// sst `tanh7_ps` (one lane).
#[inline]
pub fn tanh7(v: f32) -> f32 {
    let x = v.max(-1.139).min(1.139);
    let a = -1.0f32 / 3.0;
    let b = 2.0f32 / 15.0;
    let c = -17.0f32 / 315.0;
    let xx = x * x;
    let mut y = 1.0 + a * xx;
    let mut x4 = xx * xx;
    y += b * x4;
    x4 *= xx;
    y += c * x4;
    y * x
}

/// sst `hardclip_block8` style clamp of a block to ±1.
#[inline]
pub fn hardclip_block(d: &mut [f32]) {
    for x in d.iter_mut() {
        *x = x.min(1.0).max(-1.0);
    }
}

#[inline]
pub fn block_abs_max(d: &[f32]) -> f32 {
    let mut r = 0.0f32;
    for &x in d {
        r = r.max(x.abs());
    }
    r
}

/// Surge `Parameter::set_extend_range` (value-range side effects for the types FX use).
/// TODO(dedupe): belongs on `core::params::Parameter`.
pub fn set_extend_range(p: &mut Parameter, er: bool) {
    p.extend_range = er;
    let clamp = |p: &mut Parameter| {
        if p.val.f < p.val_min.f {
            p.val.f = p.val_min.f;
        } else if p.val.f > p.val_max.f {
            p.val.f = p.val_max.f;
        }
    };
    if !er {
        match p.ctrltype {
            Ct::percent_with_extend_to_bipolar => p.val_default.f = 0.0,
            Ct::pitch_extendable_very_low_minval => {
                p.val_min.f = -60.0;
                p.val_max.f = 60.0;
                p.val_default.f = 0.0;
                clamp(p);
            }
            Ct::freq_reson_band1 => {
                p.val_max.f = -6.6305;
                if p.val.f > p.val_max.f {
                    p.val.f = p.val_max.f;
                }
            }
            Ct::freq_reson_band2 => {
                p.val_min.f = -6.6305;
                p.val_max.f = 21.23265;
                clamp(p);
            }
            Ct::freq_reson_band3 => {
                p.val_min.f = 21.23265;
                if p.val.f < p.val_min.f {
                    p.val.f = p.val_min.f;
                }
            }
            _ => {}
        }
    } else {
        match p.ctrltype {
            Ct::percent_with_extend_to_bipolar => p.val_default.f = 0.5,
            Ct::pitch_extendable_very_low_minval => {
                p.val_min.f = -117.3763;
                p.val_max.f = 70.0;
                p.val_default.f = 3.0;
            }
            Ct::freq_reson_band1 | Ct::freq_reson_band2 | Ct::freq_reson_band3 => {
                p.val_min.f = -34.4936;
                p.val_max.f = 49.09578;
            }
            _ => {}
        }
    }
}

/// Set a parameter's float value and mirror it into the int lane (C++ `pdata` is a union).
#[inline]
pub fn set_val_f(p: &mut Parameter, f: f32) {
    p.val.f = f;
}
#[inline]
pub fn set_val_i(p: &mut Parameter, i: i32) {
    p.val.i = i;
}
