// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/CorrelatedNoise.h`. Copyright the Surge Synth Team; Vember
//! Audio (pre-2018).
// TODO(dedupe): move to core::bb

#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// `correlated_noise_o2mk2_supplied_value`. `rsqrt_ss` is computed exactly here.
#[inline]
pub fn correlated_noise_o2mk2_supplied_value(
    lastval: &mut f32,
    lastval2: &mut f32,
    correlation: f32,
    rand_pm1: f32,
) -> f32 {
    let mut wf = correlation;
    let mut wfabs = wf.abs() * 0.8;
    wfabs = 2.0 * wfabs - wfabs * wfabs;
    wf = if wf > 0.0 { wfabs } else { -wfabs };
    let m = 1.0 / (1.0 - wfabs).sqrt();
    *lastval2 = rand_pm1 * (1.0 - wfabs) - wf * *lastval2;
    *lastval = *lastval2 * (1.0 - wfabs) - wf * *lastval;
    *lastval * m
}
