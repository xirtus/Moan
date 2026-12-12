//! Original SYMP factory tones for Halcyon (designed for this engine; not
//! copied from any hardware or third-party bank).

use crate::pid::*;
use crate::{Tone, PARAMS, TONE_PARAMS};

pub struct Factory {
    pub name: &'static str,
    pub category: &'static str,
    /// (param id, value) overrides on top of the parameter defaults
    pub set: &'static [(usize, f32)],
    /// [assign mode, portamento]
    pub perf: [f32; 2],
}

impl Factory {
    pub fn tone(&self) -> Tone {
        let mut params = [0.0; TONE_PARAMS];
        for (i, p) in params.iter_mut().enumerate() {
            *p = PARAMS[i].default;
        }
        for &(id, v) in self.set {
            if id < TONE_PARAMS {
                params[id] = v;
            }
        }
        let mut name = [b' '; 10];
        for (i, c) in self.name.bytes().take(10).enumerate() {
            name[i] = c;
        }
        Tone { name, params }
    }
}

const POLY: [f32; 2] = [0.0, 0.0];

pub static FACTORY: &[Factory] = &[
    Factory { name: "Halcyon Pad", category: "Pad", perf: POLY, set: &[
        (DCO1_WAVE, 3.0), (DCO2_WAVE, 3.0), (DCO2_FINE, 9.0), (VCF_CUTOFF, 62.0), (VCF_RES, 18.0),
        (VCF_ENV, 30.0), (ENV1_A, 70.0), (ENV1_D, 90.0), (ENV1_S, 70.0), (ENV1_R, 85.0),
        (ENV2_A, 64.0), (ENV2_D, 80.0), (ENV2_S, 115.0), (ENV2_R, 88.0), (CHORUS, 2.0),
        (LFO_RATE, 40.0), (VCF_LFO, 10.0)] },
    Factory { name: "Night Brass", category: "Brass", perf: POLY, set: &[
        (DCO2_FINE, 11.0), (VCF_CUTOFF, 48.0), (VCF_RES, 10.0), (VCF_ENV, 78.0), (VCF_DYN, 2.0),
        (ENV1_A, 38.0), (ENV1_D, 72.0), (ENV1_S, 55.0), (ENV1_R, 45.0), (ENV2_A, 20.0),
        (ENV2_S, 110.0), (ENV2_R, 45.0), (CHORUS, 1.0), (LFO_DELAY, 70.0), (DCO1_LFO, 10.0), (DCO2_LFO, 10.0)] },
    Factory { name: "Velvet Str", category: "Strings", perf: POLY, set: &[
        (DCO1_WAVE, 3.0), (DCO2_WAVE, 2.0), (DCO2_RANGE, 2.0), (MIX_DCO2, 70.0), (HPF, 1.0),
        (VCF_CUTOFF, 78.0), (VCF_ENV, 18.0), (ENV1_A, 60.0), (ENV2_A, 58.0), (ENV2_S, 118.0),
        (ENV2_R, 80.0), (CHORUS, 2.0), (LFO_DELAY, 60.0), (DCO1_LFO, 14.0), (DCO2_LFO, 14.0), (LFO_RATE, 78.0)] },
    Factory { name: "Glass Bells", category: "Bell", perf: POLY, set: &[
        (DCO1_WAVE, 1.0), (DCO2_WAVE, 1.0), (DCO2_RANGE, 2.0), (DCO2_TUNE, 7.0), (DCO2_XMOD, 3.0),
        (VCF_CUTOFF, 92.0), (VCF_ENV, 25.0), (VCF_KEY, 100.0), (ENV1_D, 70.0), (ENV1_S, 0.0),
        (VCA_MODE, 1.0), (ENV2_D, 95.0), (ENV2_S, 0.0), (ENV2_R, 90.0), (ENV2_KEY, 2.0), (CHORUS, 1.0), (VCA_DYN, 2.0)] },
    Factory { name: "Sync Razor", category: "Lead", perf: [2.0, 20.0], set: &[
        (DCO2_XMOD, 1.0), (DCO2_RANGE, 2.0), (DCO2_ENV, 85.0), (DCO_ENV_MODE, 3.0), (MIX_DCO1, 40.0),
        (MIX_DCO2, 120.0), (VCF_CUTOFF, 85.0), (VCF_RES, 30.0), (VCF_ENV, 30.0), (ENV1_D, 75.0),
        (ENV1_S, 20.0), (ENV2_S, 120.0), (CHORUS, 0.0), (LFO_DELAY, 55.0), (DCO1_LFO, 16.0), (DCO2_LFO, 16.0)] },
    Factory { name: "Pulse Bass", category: "Bass", perf: [2.0, 0.0], set: &[
        (DCO1_RANGE, 0.0), (DCO1_WAVE, 2.0), (DCO2_RANGE, 0.0), (DCO2_WAVE, 3.0), (DCO2_FINE, 4.0),
        (VCF_CUTOFF, 34.0), (VCF_RES, 45.0), (VCF_ENV, 80.0), (VCF_DYN, 2.0), (ENV1_D, 52.0),
        (ENV1_S, 10.0), (ENV1_R, 30.0), (ENV2_D, 60.0), (ENV2_S, 100.0), (ENV2_R, 25.0), (CHORUS, 0.0)] },
    Factory { name: "Fog Choir", category: "Pad", perf: POLY, set: &[
        (DCO1_WAVE, 2.0), (DCO2_WAVE, 2.0), (DCO2_FINE, 14.0), (HPF, 2.0), (VCF_CUTOFF, 58.0),
        (VCF_RES, 62.0), (VCF_ENV, 10.0), (ENV2_A, 75.0), (ENV2_S, 120.0), (ENV2_R, 92.0),
        (CHORUS, 2.0), (LFO_WAVE, 2.0), (LFO_RATE, 30.0), (VCF_LFO, 20.0)] },
    Factory { name: "Tape Clav", category: "Keys", perf: POLY, set: &[
        (DCO1_WAVE, 2.0), (DCO2_WAVE, 1.0), (DCO2_RANGE, 2.0), (HPF, 2.0), (VCF_CUTOFF, 55.0),
        (VCF_RES, 35.0), (VCF_ENV, 70.0), (VCF_DYN, 3.0), (ENV1_D, 48.0), (ENV1_S, 0.0),
        (ENV2_D, 62.0), (ENV2_S, 30.0), (ENV2_R, 30.0), (CHORUS, 1.0), (VCA_DYN, 2.0)] },
    Factory { name: "Satin Keys", category: "Keys", perf: POLY, set: &[
        (DCO1_WAVE, 1.0), (DCO2_WAVE, 3.0), (DCO2_RANGE, 2.0), (MIX_DCO2, 45.0), (MIX_ENV, 60.0),
        (MIX_ENV_MODE, 3.0), (VCF_CUTOFF, 60.0), (VCF_ENV, 40.0), (ENV1_D, 62.0), (ENV1_S, 0.0),
        (ENV2_D, 92.0), (ENV2_S, 20.0), (ENV2_R, 70.0), (ENV2_KEY, 1.0), (CHORUS, 1.0), (VCA_DYN, 2.0)] },
    Factory { name: "Neon Pluck", category: "Pluck", perf: POLY, set: &[
        (DCO2_FINE, 8.0), (VCF_CUTOFF, 40.0), (VCF_RES, 50.0), (VCF_ENV, 85.0), (ENV1_D, 50.0),
        (ENV1_S, 0.0), (ENV1_R, 50.0), (ENV2_D, 55.0), (ENV2_S, 0.0), (ENV2_R, 55.0), (CHORUS, 2.0)] },
    Factory { name: "Cathode Bell", category: "Bell", perf: POLY, set: &[
        (DCO1_WAVE, 3.0), (DCO2_WAVE, 1.0), (DCO2_RANGE, 3.0), (DCO2_TUNE, 3.0), (DCO2_XMOD, 3.0),
        (MIX_DCO1, 60.0), (VCF_CUTOFF, 100.0), (VCF_ENV, 15.0), (ENV1_D, 85.0), (ENV1_S, 0.0),
        (VCA_MODE, 1.0), (ENV2_D, 100.0), (ENV2_S, 0.0), (ENV2_R, 95.0), (CHORUS, 2.0)] },
    Factory { name: "Deep Sub", category: "Bass", perf: [2.0, 0.0], set: &[
        (DCO1_RANGE, 0.0), (DCO1_WAVE, 1.0), (DCO2_RANGE, 1.0), (MIX_DCO2, 50.0), (VCF_CUTOFF, 38.0),
        (VCF_RES, 15.0), (VCF_ENV, 40.0), (ENV1_D, 60.0), (ENV1_S, 30.0), (ENV2_S, 120.0), (ENV2_R, 30.0), (CHORUS, 0.0)] },
    Factory { name: "Wire Scream", category: "Lead", perf: [1.0, 25.0], set: &[
        (DCO2_XMOD, 2.0), (DCO1_WAVE, 3.0), (DCO2_RANGE, 2.0), (DCO1_ENV, 60.0), (DCO_ENV_MODE, 1.0),
        (VCF_CUTOFF, 80.0), (VCF_RES, 55.0), (VCF_ENV, 25.0), (ENV2_S, 120.0), (CHORUS, 1.0),
        (LFO_DELAY, 50.0), (DCO1_LFO, 20.0), (DCO2_LFO, 20.0)] },
    Factory { name: "Ice Organ", category: "Organ", perf: POLY, set: &[
        (DCO1_WAVE, 1.0), (DCO2_WAVE, 1.0), (DCO2_RANGE, 2.0), (DCO2_TUNE, 7.0), (DCO2_FINE, 0.0),
        (VCF_CUTOFF, 95.0), (VCF_ENV, 0.0), (VCA_MODE, 0.0), (CHORUS, 2.0), (VCA_DYN, 0.0), (VCF_DYN, 0.0)] },
    Factory { name: "Wind Shear", category: "FX", perf: POLY, set: &[
        (DCO1_WAVE, 0.0), (DCO2_WAVE, 0.0), (VCF_CUTOFF, 60.0), (VCF_RES, 95.0), (VCF_LFO, 60.0),
        (VCF_ENV, 30.0), (ENV1_A, 90.0), (ENV1_D, 100.0), (ENV2_A, 85.0), (ENV2_S, 120.0),
        (ENV2_R, 100.0), (LFO_WAVE, 0.0), (LFO_RATE, 50.0), (CHORUS, 2.0)] },
    Factory { name: "Unison Saw", category: "Lead", perf: [1.0, 10.0], set: &[
        (DCO2_FINE, 18.0), (VCF_CUTOFF, 70.0), (VCF_RES, 25.0), (VCF_ENV, 45.0), (ENV1_D, 70.0),
        (ENV1_S, 50.0), (ENV2_S, 118.0), (ENV2_R, 40.0), (CHORUS, 1.0)] },
];
