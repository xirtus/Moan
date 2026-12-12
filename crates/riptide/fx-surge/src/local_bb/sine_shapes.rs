// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `SineOscillator::valueFromSinAndCos` (Surge XT `dsp/oscillators/SineOscillator.cpp`)
//! and sst-basic-blocks `dsp/FastMath.h` `fastsin`/`fastcos`.
//! Copyright the Surge Synth Team; the Padé approximations follow JUCE's `FastMathApproximations`.
// TODO(dedupe): move to core::bb (shared with the sine oscillator)

/// Padé approximation of sin, valid on [-pi, pi].
#[inline]
pub fn fastsin(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = -x
        * (-11511339840.0f32 + x2 * (1640635920.0f32 + x2 * (-52785432.0f32 + x2 * 479249.0f32)));
    let denominator =
        11511339840.0f32 + x2 * (277920720.0f32 + x2 * (3177720.0f32 + x2 * 18361.0f32));
    numerator / denominator
}

/// Padé approximation of cos, valid on [-pi, pi].
#[inline]
pub fn fastcos(x: f32) -> f32 {
    let x2 = x * x;
    let numerator =
        -(-39251520.0f32 + x2 * (18471600.0f32 + x2 * (-1075032.0f32 + 14615.0f32 * x2)));
    let denominator = 39251520.0f32 + x2 * (1154160.0f32 + x2 * (16632.0f32 + x2 * 127.0f32));
    numerator / denominator
}

#[inline]
fn calcquadrant(s: f32, c: f32) -> f32 {
    let slt = if s <= 0.0 { 1.0f32 } else { 0.0 };
    let clt = if c <= 0.0 { 1.0f32 } else { 0.0 };
    (3.0 * slt + clt) + (1.0 - 2.0 * (slt * clt))
}

#[inline]
fn sel(m: bool, v: f32) -> f32 {
    if m {
        v
    } else {
        0.0
    }
}

#[inline]
fn pm1(m: bool) -> f32 {
    if m {
        1.0
    } else {
        -1.0
    }
}

/// Wave shape `mode` (0..=31) built from sin(x) and cos(x).
pub fn value_from_sin_and_cos(s: f32, c: f32, mode: i32) -> f32 {
    let s2x = || 2.0 * (s * c);
    let c2x = || 1.0 - 2.0 * (s * s);
    match mode {
        0 => s,
        1 => {
            let c2 = c2x();
            if s >= 0.0 {
                0.5 * (1.0 - c2)
            } else {
                0.5 * (c2 - 1.0)
            }
        }
        2 => sel(s >= 0.0, s),
        3 => sel(s >= 0.0, 0.5 * (1.0 - c2x())),
        4 => sel(s >= 0.0, s2x()),
        5 => sel(s >= 0.0, value_from_sin_and_cos(s2x(), c2x(), 1)),
        6 => sel(s >= 0.0, s2x()).abs(),
        7 => value_from_sin_and_cos(s, c, 5).abs(),
        8 => 2.0 * sel(s >= 0.0, s) - 1.0,
        9 => sel(s * c <= 0.0, s),
        10 => sel(s * c >= 0.0, s),
        11 => 2.0 * value_from_sin_and_cos(s, c, 3) - 1.0,
        12 => s2x() * pm1(c >= 0.0),
        13 => {
            let v = s2x();
            let signflip = 1.0 - sel(s <= 0.0, 2.0);
            sel(v >= 0.0, signflip * v)
        }
        14 => sel(s >= 0.0, c2x().abs()),
        15 => sel(c >= 0.0, if s >= 0.0 { 1.0 - s } else { -1.0 - s }),
        16 => sel(c >= 0.0, if s >= 0.0 { 1.0 - s } else { c - 1.0 }),
        17 => pm1(s >= 0.0) - s,
        18 => {
            if c <= 0.0 {
                c
            } else {
                pm1(s >= 0.0) * s2x()
            }
        }
        19 => {
            let (v2, c2) = (s2x(), c2x());
            let s4x = 2.0 * (v2 * c2);
            if s >= 0.0 {
                if c >= 0.0 {
                    v2
                } else {
                    -s4x
                }
            } else {
                s
            }
        }
        20 => {
            if s * c >= 0.0 {
                s
            } else {
                pm1(s >= 0.0)
            }
        }
        21 => {
            if s * c >= 0.0 {
                pm1(s >= 0.0)
            } else {
                s
            }
        }
        22 => sel(c >= 0.0, s),
        23 => sel(c <= 0.0, s),
        24 => {
            if s >= 0.0 {
                1.0 - s
            } else {
                s
            }
        }
        25 => sel(s >= 0.0, s2x() / calcquadrant(s, c)),
        26 => sel(!(s <= 0.0 && c <= 0.0), s),
        27 => s2x() / calcquadrant(s, c),
        28 => {
            let sw = pm1(s >= 0.0);
            let pm = pm1(s * c < 0.0);
            sw + pm * c
        }
        29 => {
            let h1 = s >= 0.0;
            let q2 = h1 && c <= 0.0;
            let fh = sel(h1, 1.0);
            fh + fh * (c * (-1.0 + 2.0 * sel(q2, 1.0)))
        }
        30 => sel(s >= 0.0, value_from_sin_and_cos(s2x(), c2x(), 28)),
        31 => value_from_sin_and_cos(s, c, 30).abs(),
        _ => 0.0,
    }
}
