// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/CorrelatedNoise.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later).
#[allow(unused_imports)]
use crate::util::*;

/// Second-order correlated noise from a supplied bipolar uniform random value. `lastval` /
/// `lastval2` are the filter state.
///
/// Upstream normalises with `_mm_rsqrt_ss` (a ~12-bit hardware estimate whose exact bits differ
/// between CPUs); this port uses the exact `1 / sqrt(m)`.
#[inline]
pub fn correlated_noise_o2mk2_supplied_value(
    lastval: &mut f32,
    lastval2: &mut f32,
    correlation: f32,
    bipolar_uniform_rand_value: f32,
) -> f32 {
    let mut wf = correlation;
    let mut wfabs = wf.abs() * 0.8;
    // wfabs = 1.f - (1.f-wfabs)*(1.f-wfabs);
    wfabs = 2.0 * wfabs - wfabs * wfabs;

    if wf > 0.0 {
        wf = wfabs;
    } else {
        wf = -wfabs;
    }
    let mut m = 1.0 - wfabs;
    // float m = 1.f/sqrt(1.f-wfabs);
    m = 1.0 / m.sqrt();
    // if (wf>0.f) m *= 1 + wf*8;

    let rand11 = bipolar_uniform_rand_value;
    *lastval2 = rand11 * (1.0 - wfabs) - wf * *lastval2;
    *lastval = *lastval2 * (1.0 - wfabs) - wf * *lastval;
    *lastval * m
}

#[inline]
pub fn correlated_noise_o2mk2_suppliedrng(
    lastval: &mut f32,
    lastval2: &mut f32,
    correlation: f32,
    urng: &mut dyn FnMut() -> f32,
) -> f32 {
    correlated_noise_o2mk2_supplied_value(lastval, lastval2, correlation, urng())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bb::rng::SurgeRng;
    #[test]
    fn bounded_and_finite() {
        let rng = SurgeRng::new(1234);
        for &c in &[-1.0f32, -0.5, 0.0, 0.5, 1.0] {
            let (mut l1, mut l2) = (0.0f32, 0.0f32);
            let mut mx = 0.0f32;
            let mut urng = || rng.unifpm1();
            for _ in 0..10000 {
                let v = correlated_noise_o2mk2_suppliedrng(&mut l1, &mut l2, c, &mut urng);
                assert!(v.is_finite());
                mx = mx.max(v.abs());
            }
            assert!(mx > 0.01 && mx < 10.0, "{c} {mx}");
        }
    }
}
