// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/PanLaws.h` (Copyright 2019-2026 Paul Walker and the Surge
//! Synth Team, GPL-3.0-or-later). Namespace `pan_laws`.

/// L R RinL LinR
pub type PanMatrix = [f32; 4];

const PI_2_F: f32 = (core::f64::consts::PI * 0.5) as f32;
const PI_F: f32 = core::f64::consts::PI as f32;

/// These are shamelessly borrowed/copied/adapted from MixMaster. Thanks marc!
/// Returns `(sin, cos)`.
#[inline]
pub fn sin_cos(mut theta: f32) -> (f32, f32) {
    let mut t2 = theta * theta;
    let mut t3 = t2 * theta;
    let dest_sin = theta + t3 * (-0.166666667f32 + t2 * 0.00833333333f32);
    theta = PI_2_F - theta;
    t2 = theta * theta;
    t3 = t2 * theta;
    let dest_cos = theta + t3 * (-0.166666667f32 + t2 * 0.00833333333f32);
    (dest_sin, dest_cos)
}

pub const SQRT2: f32 = 1.414213562373095;

/// Returns `(sin * sqrt2, cos * sqrt2)`.
#[inline]
pub fn sin_cos_sqrt2(theta: f32) -> (f32, f32) {
    let (s, c) = sin_cos(theta);
    (s * SQRT2, c * SQRT2)
}

#[inline]
pub fn mono_linear(pan: f32, res: &mut PanMatrix) {
    res[3] = pan * 2.0;
    res[0] = 2.0 - res[3];
}

#[inline]
pub fn mono_equal_power(pan: f32, res: &mut PanMatrix) {
    res[1] = 0.0;
    res[2] = 0.0;
    let (s, c) = sin_cos_sqrt2(pan * PI_2_F);
    res[3] = s;
    res[0] = c;
}

#[inline]
pub fn mono_equal_power_unity_gain_at_extrema(pan: f32, res: &mut PanMatrix) {
    res[1] = 0.0;
    res[2] = 0.0;
    let (s, c) = sin_cos(pan * PI_2_F);
    res[3] = s;
    res[0] = c;
}

#[inline]
pub fn stereo_equal_power(pan: f32, res: &mut PanMatrix) {
    res[2] = 0.0;
    res[3] = 0.0;
    if pan == 0.5 {
        res[0] = 1.0;
        res[1] = 1.0;
    } else {
        let (s, c) = sin_cos_sqrt2(pan * PI_2_F);
        res[1] = s;
        res[0] = c;
    }
}

#[inline]
pub fn stereo_true_panning(pan: f32, res: &mut PanMatrix) {
    if pan == 0.5 {
        res[0] = 1.0;
        res[1] = 1.0;
        res[2] = 0.0;
        res[3] = 0.0;
    } else if pan > 0.5 {
        res[1] = 1.0;
        res[2] = 0.0;
        let (s, c) = sin_cos((pan - 0.5) * PI_F);
        res[3] = s;
        res[0] = c;
    } else {
        let (s, c) = sin_cos(pan * PI_F);
        res[1] = s;
        res[2] = c;
        res[0] = 1.0;
        res[3] = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center() {
        let mut m = [0.0; 4];
        mono_equal_power(0.5, &mut m);
        assert!((m[0] - 1.0).abs() < 1e-3 && (m[3] - 1.0).abs() < 1e-3);
        mono_equal_power_unity_gain_at_extrema(0.5, &mut m);
        assert!((m[0] - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
        mono_linear(0.5, &mut m);
        assert_eq!((m[0], m[3]), (1.0, 1.0));
        stereo_equal_power(0.5, &mut m);
        assert_eq!(m, [1.0, 1.0, 0.0, 0.0]);
        stereo_true_panning(0.5, &mut m);
        assert_eq!(m, [1.0, 1.0, 0.0, 0.0]);
        stereo_true_panning(1.0, &mut m);
        assert!(m[0].abs() < 1e-2 && (m[3] - 1.0).abs() < 1e-2 && m[1] == 1.0);
        stereo_true_panning(0.0, &mut m);
        assert!(m[1].abs() < 1e-6 && (m[2] - 1.0).abs() < 1e-2 && m[0] == 1.0);
    }
}
