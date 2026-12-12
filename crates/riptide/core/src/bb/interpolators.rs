// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/Interpolators.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later).

#[inline]
pub fn cubic_ipol(y0: f32, y1: f32, y2: f32, y3: f32, mu: f32) -> f32 {
    let mu2 = mu * mu;
    let a0 = y3 - y2 - y0 + y1;
    let a1 = y0 - y1 - a0;
    let a2 = y2 - y0;
    let a3 = y1;
    a0 * mu * mu2 + a1 * mu2 + a2 * mu + a3
}

#[inline]
pub fn quad_bspline(y0: f32, y1: f32, y2: f32, mu: f32) -> f32 {
    0.5 * (y2 * (mu * mu)
        + y1 * (-2.0 * mu * mu + 2.0 * mu + 1.0)
        + y0 * (mu * mu - 2.0 * mu + 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoints() {
        assert_eq!(cubic_ipol(0.0, 1.0, 2.0, 3.0, 0.0), 1.0);
        assert!((cubic_ipol(0.0, 1.0, 2.0, 3.0, 1.0) - 2.0).abs() < 1e-6);
        assert!((cubic_ipol(0.0, 1.0, 2.0, 3.0, 0.5) - 1.5).abs() < 1e-6);
        assert!((quad_bspline(1.0, 1.0, 1.0, 0.3) - 1.0).abs() < 1e-6);
    }
}
