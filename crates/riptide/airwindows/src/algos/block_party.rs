// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows BlockParty: port of `libs/airwindows/src/{BlockParty.h, BlockParty.cpp, BlockPartyProc.cpp}` as shipped in Surge XT.
//! Airwindows is Copyright (c) Chris Johnson (MIT licence, see NOTICE.md); the Surge
//! adaptation is Copyright the Surge Synth Team (GPL-3.0-or-later).
//! Mechanically translated from the clang AST by `tools/transpile.py`: same arithmetic,
//! same evaluation order, `long double` as `f64`. Do not hand-edit; regenerate instead.
#![allow(
    clippy::all,
    unused_parens,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_braces,
    non_snake_case,
    unreachable_code,
    dead_code,
    unused_labels,
    non_upper_case_globals,
    unused_imports
)]
use crate::base::*;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

fn pinParameter(mut data: f32) -> f32 {
    if (data < 0_f32) {
        return 0_f32;
    }
    if (data > 1_f32) {
        return 1_f32;
    }
    return data;
}

pub const NUM_PARAMETERS: usize = 2;

pub struct BlockParty {
    pub base: AwBase,
    fpd: u32,
    A: f32,
    B: f32,
    muVaryL: f64,
    muAttackL: f64,
    muNewSpeedL: f64,
    muSpeedAL: f64,
    muSpeedBL: f64,
    muSpeedCL: f64,
    muSpeedDL: f64,
    muSpeedEL: f64,
    muCoefficientAL: f64,
    muCoefficientBL: f64,
    muCoefficientCL: f64,
    muCoefficientDL: f64,
    muCoefficientEL: f64,
    lastCoefficientAL: f64,
    lastCoefficientBL: f64,
    lastCoefficientCL: f64,
    lastCoefficientDL: f64,
    mergedCoefficientsL: f64,
    thresholdL: f64,
    thresholdBL: f64,
    muVaryR: f64,
    muAttackR: f64,
    muNewSpeedR: f64,
    muSpeedAR: f64,
    muSpeedBR: f64,
    muSpeedCR: f64,
    muSpeedDR: f64,
    muSpeedER: f64,
    muCoefficientAR: f64,
    muCoefficientBR: f64,
    muCoefficientCR: f64,
    muCoefficientDR: f64,
    muCoefficientER: f64,
    lastCoefficientAR: f64,
    lastCoefficientBR: f64,
    lastCoefficientCR: f64,
    lastCoefficientDR: f64,
    mergedCoefficientsR: f64,
    thresholdR: f64,
    thresholdBR: f64,
    count: i32,
    fpFlip: bool,
}

impl BlockParty {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(BlockParty {
            base: AwBase::new(2),
            fpd: 0,
            A: 0.0,
            B: 0.0,
            muVaryL: 0.0,
            muAttackL: 0.0,
            muNewSpeedL: 0.0,
            muSpeedAL: 0.0,
            muSpeedBL: 0.0,
            muSpeedCL: 0.0,
            muSpeedDL: 0.0,
            muSpeedEL: 0.0,
            muCoefficientAL: 0.0,
            muCoefficientBL: 0.0,
            muCoefficientCL: 0.0,
            muCoefficientDL: 0.0,
            muCoefficientEL: 0.0,
            lastCoefficientAL: 0.0,
            lastCoefficientBL: 0.0,
            lastCoefficientCL: 0.0,
            lastCoefficientDL: 0.0,
            mergedCoefficientsL: 0.0,
            thresholdL: 0.0,
            thresholdBL: 0.0,
            muVaryR: 0.0,
            muAttackR: 0.0,
            muNewSpeedR: 0.0,
            muSpeedAR: 0.0,
            muSpeedBR: 0.0,
            muSpeedCR: 0.0,
            muSpeedDR: 0.0,
            muSpeedER: 0.0,
            muCoefficientAR: 0.0,
            muCoefficientBR: 0.0,
            muCoefficientCR: 0.0,
            muCoefficientDR: 0.0,
            muCoefficientER: 0.0,
            lastCoefficientAR: 0.0,
            lastCoefficientBR: 0.0,
            lastCoefficientCR: 0.0,
            lastCoefficientDR: 0.0,
            mergedCoefficientsR: 0.0,
            thresholdR: 0.0,
            thresholdBR: 0.0,
            count: 0,
            fpFlip: false,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((1_f64) as f32);
        self.fpd = ((17) as u32);
        self.muSpeedAL = ((10000) as f64);
        self.muSpeedBL = ((10000) as f64);
        self.muSpeedCL = ((10000) as f64);
        self.muSpeedDL = ((10000) as f64);
        self.muSpeedEL = ((10000) as f64);
        self.muCoefficientAL = ((1) as f64);
        self.muCoefficientBL = ((1) as f64);
        self.muCoefficientCL = ((1) as f64);
        self.muCoefficientDL = ((1) as f64);
        self.muCoefficientEL = ((1) as f64);
        self.lastCoefficientAL = ((1) as f64);
        self.lastCoefficientBL = ((1) as f64);
        self.lastCoefficientCL = ((1) as f64);
        self.lastCoefficientDL = ((1) as f64);
        self.mergedCoefficientsL = ((1) as f64);
        self.thresholdL = 1_f64;
        self.thresholdBL = 1_f64;
        self.muVaryL = ((1) as f64);
        self.muSpeedAR = ((10000) as f64);
        self.muSpeedBR = ((10000) as f64);
        self.muSpeedCR = ((10000) as f64);
        self.muSpeedDR = ((10000) as f64);
        self.muSpeedER = ((10000) as f64);
        self.muCoefficientAR = ((1) as f64);
        self.muCoefficientBR = ((1) as f64);
        self.muCoefficientCR = ((1) as f64);
        self.muCoefficientDR = ((1) as f64);
        self.muCoefficientER = ((1) as f64);
        self.lastCoefficientAR = ((1) as f64);
        self.lastCoefficientBR = ((1) as f64);
        self.lastCoefficientCR = ((1) as f64);
        self.lastCoefficientDR = ((1) as f64);
        self.mergedCoefficientsR = ((1) as f64);
        self.thresholdR = 1_f64;
        self.thresholdBR = 1_f64;
        self.muVaryR = ((1) as f64);
        self.count = 1;
        self.fpFlip = true;
    }
}

impl AirWin for BlockParty {
    fn base(&self) -> &AwBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut AwBase {
        &mut self.base
    }

    fn set_parameter(&mut self, mut index: i32, mut value: f32) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    self.A = value;
                    break 'sw1;
                }
                1 => {
                    self.B = value;
                    break 'sw1;
                }
                _ => {}
            }
        }
    }

    fn get_parameter(&mut self, mut index: i32) -> f32 {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    return self.A;
                    break 'sw1;
                }
                1 => {
                    return self.B;
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
        return ((0_f64) as f32);
    }

    fn get_parameter_name(&mut self, mut index: i32, text: &mut String) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "Pound");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Mix");
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn get_parameter_display(
        &mut self,
        mut index: i32,
        text: &mut String,
        mut extVal: f32,
        mut isExternal: bool,
    ) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.A }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.B }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "%");
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f32 = ((atof(str)) as f32);
        (*f) = ((((v) as f64) / 100_f64) as f32);
        return true;
    }

    fn process_replacing(
        &mut self,
        inputs: [&[f32]; 2],
        outputs: [&mut [f32]; 2],
        mut sampleFrames: i32,
    ) {
        let [inputs0, inputs1] = inputs;
        let [outputs0, outputs1] = outputs;
        let mut in1: usize = 0;
        let mut in2: usize = 0;
        let mut out1: usize = 0;
        let mut out2: usize = 0;
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut targetthreshold: f64 =
            (1.01_f64 - (1_f64 - pow((1_f64 - (((self.A) as f64) * 0.5_f64)), ((4) as f64))));
        let mut wet: f64 = ((self.B) as f64);
        let mut voicing: f64 = 0.6180339887498949_f64;
        if (overallscale > 0_f64) {
            voicing /= overallscale;
        }
        if (voicing < 0_f64) {
            voicing = 0_f64;
        }
        if (voicing > 1_f64) {
            voicing = 1_f64;
        }
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            let mut muMakeupGainL: f64 = (1_f64 / self.thresholdL);
            let mut outMakeupGainL: f64 = sqrt(muMakeupGainL);
            muMakeupGainL += outMakeupGainL;
            muMakeupGainL *= 0.5_f64;
            let mut releaseL: f64 = (self.mergedCoefficientsL * 32768_f64);
            releaseL /= overallscale;
            let mut fastestL: f64 = sqrt(releaseL);
            let mut lastCorrectionL: f64 = self.mergedCoefficientsL;
            let mut muMakeupGainR: f64 = (1_f64 / self.thresholdR);
            let mut outMakeupGainR: f64 = sqrt(muMakeupGainR);
            muMakeupGainR += outMakeupGainR;
            muMakeupGainR *= 0.5_f64;
            let mut releaseR: f64 = (self.mergedCoefficientsR * 32768_f64);
            releaseR /= overallscale;
            let mut fastestR: f64 = sqrt(releaseR);
            let mut lastCorrectionR: f64 = self.mergedCoefficientsR;
            if (muMakeupGainL != 1_f64) {
                inputSampleL = (inputSampleL * muMakeupGainL);
            }
            if (muMakeupGainR != 1_f64) {
                inputSampleR = (inputSampleR * muMakeupGainR);
            }
            if ((self.count < 1) || (self.count > 3)) {
                self.count = 1;
            }
            'sw1: {
                let __sw = self.count;
                match __sw {
                    1 => {
                        if (fabs(inputSampleL) > self.thresholdL) {
                            if (inputSampleL > 0_f64) {
                                inputSampleL = ((inputSampleL * voicing)
                                    + (targetthreshold * (1_f64 - voicing)));
                                self.thresholdL = fabs(inputSampleL);
                            } else {
                                inputSampleL = ((inputSampleL * voicing)
                                    - (targetthreshold * (1_f64 - voicing)));
                                self.thresholdL = fabs(inputSampleL);
                            }
                            self.muVaryL = (targetthreshold / fabs(inputSampleL));
                            self.muAttackL = sqrt(fabs(self.muSpeedAL));
                            self.muCoefficientAL =
                                (self.muCoefficientAL * (self.muAttackL - 1_f64));
                            if (self.muVaryL < self.thresholdL) {
                                self.muCoefficientAL = (self.muCoefficientAL + targetthreshold);
                            } else {
                                self.muCoefficientAL = (self.muCoefficientAL + self.muVaryL);
                            }
                            self.muCoefficientAL = (self.muCoefficientAL / self.muAttackL);
                        } else {
                            self.thresholdL = targetthreshold;
                            self.muCoefficientAL = (self.muCoefficientAL
                                * ((self.muSpeedAL * self.muSpeedAL) - 1_f64));
                            self.muCoefficientAL = (self.muCoefficientAL + 1_f64);
                            self.muCoefficientAL =
                                (self.muCoefficientAL / (self.muSpeedAL * self.muSpeedAL));
                        }
                        self.muNewSpeedL = (self.muSpeedAL * (self.muSpeedAL - ((1) as f64)));
                        self.muNewSpeedL =
                            ((self.muNewSpeedL + fabs((inputSampleL * releaseL))) + fastestL);
                        self.muSpeedAL = (self.muNewSpeedL / self.muSpeedAL);
                        self.lastCoefficientAL = pow(self.muCoefficientAL, ((2) as f64));
                        self.mergedCoefficientsL = self.lastCoefficientBL;
                        self.mergedCoefficientsL += self.lastCoefficientAL;
                        self.lastCoefficientAL *= (1_f64 - lastCorrectionL);
                        self.lastCoefficientAL += (self.muCoefficientAL * lastCorrectionL);
                        self.lastCoefficientBL = self.lastCoefficientAL;
                        if (fabs(inputSampleR) > self.thresholdR) {
                            if (inputSampleR > 0_f64) {
                                inputSampleR = ((inputSampleR * voicing)
                                    + (targetthreshold * (1_f64 - voicing)));
                                self.thresholdR = fabs(inputSampleR);
                            } else {
                                inputSampleR = ((inputSampleR * voicing)
                                    - (targetthreshold * (1_f64 - voicing)));
                                self.thresholdR = fabs(inputSampleR);
                            }
                            self.muVaryR = (targetthreshold / fabs(inputSampleR));
                            self.muAttackR = sqrt(fabs(self.muSpeedAR));
                            self.muCoefficientAR =
                                (self.muCoefficientAR * (self.muAttackR - 1_f64));
                            if (self.muVaryR < self.thresholdR) {
                                self.muCoefficientAR = (self.muCoefficientAR + targetthreshold);
                            } else {
                                self.muCoefficientAR = (self.muCoefficientAR + self.muVaryR);
                            }
                            self.muCoefficientAR = (self.muCoefficientAR / self.muAttackR);
                        } else {
                            self.thresholdR = targetthreshold;
                            self.muCoefficientAR = (self.muCoefficientAR
                                * ((self.muSpeedAR * self.muSpeedAR) - 1_f64));
                            self.muCoefficientAR = (self.muCoefficientAR + 1_f64);
                            self.muCoefficientAR =
                                (self.muCoefficientAR / (self.muSpeedAR * self.muSpeedAR));
                        }
                        self.muNewSpeedR = (self.muSpeedAR * (self.muSpeedAR - ((1) as f64)));
                        self.muNewSpeedR =
                            ((self.muNewSpeedR + fabs((inputSampleR * releaseR))) + fastestR);
                        self.muSpeedAR = (self.muNewSpeedR / self.muSpeedAR);
                        self.lastCoefficientAR = pow(self.muCoefficientAR, ((2) as f64));
                        self.mergedCoefficientsR = self.lastCoefficientBR;
                        self.mergedCoefficientsR += self.lastCoefficientAR;
                        self.lastCoefficientAR *= (1_f64 - lastCorrectionR);
                        self.lastCoefficientAR += (self.muCoefficientAR * lastCorrectionR);
                        self.lastCoefficientBR = self.lastCoefficientAR;
                        break 'sw1;
                    }
                    2 => {
                        if (fabs(inputSampleL) > self.thresholdL) {
                            if (inputSampleL > 0_f64) {
                                inputSampleL = ((inputSampleL * voicing)
                                    + (targetthreshold * (1_f64 - voicing)));
                                self.thresholdL = fabs(inputSampleL);
                            } else {
                                inputSampleL = ((inputSampleL * voicing)
                                    - (targetthreshold * (1_f64 - voicing)));
                                self.thresholdL = fabs(inputSampleL);
                            }
                            self.muVaryL = (targetthreshold / fabs(inputSampleL));
                            self.muAttackL = sqrt(fabs(self.muSpeedBL));
                            self.muCoefficientBL =
                                (self.muCoefficientBL * (self.muAttackL - ((1) as f64)));
                            if (self.muVaryL < self.thresholdL) {
                                self.muCoefficientBL = (self.muCoefficientBL + targetthreshold);
                            } else {
                                self.muCoefficientBL = (self.muCoefficientBL + self.muVaryL);
                            }
                            self.muCoefficientBL = (self.muCoefficientBL / self.muAttackL);
                        } else {
                            self.thresholdL = targetthreshold;
                            self.muCoefficientBL = (self.muCoefficientBL
                                * ((self.muSpeedBL * self.muSpeedBL) - 1_f64));
                            self.muCoefficientBL = (self.muCoefficientBL + 1_f64);
                            self.muCoefficientBL =
                                (self.muCoefficientBL / (self.muSpeedBL * self.muSpeedBL));
                        }
                        self.muNewSpeedL = (self.muSpeedBL * (self.muSpeedBL - ((1) as f64)));
                        self.muNewSpeedL =
                            ((self.muNewSpeedL + fabs((inputSampleL * releaseL))) + fastestL);
                        self.muSpeedBL = (self.muNewSpeedL / self.muSpeedBL);
                        self.lastCoefficientAL = pow(self.muCoefficientBL, ((2) as f64));
                        self.mergedCoefficientsL = self.lastCoefficientBL;
                        self.mergedCoefficientsL += self.lastCoefficientAL;
                        self.lastCoefficientAL *= (1_f64 - lastCorrectionL);
                        self.lastCoefficientAL += (self.muCoefficientBL * lastCorrectionL);
                        self.lastCoefficientBL = self.lastCoefficientAL;
                        if (fabs(inputSampleR) > self.thresholdR) {
                            if (inputSampleR > 0_f64) {
                                inputSampleR = ((inputSampleR * voicing)
                                    + (targetthreshold * (1_f64 - voicing)));
                                self.thresholdR = fabs(inputSampleR);
                            } else {
                                inputSampleR = ((inputSampleR * voicing)
                                    - (targetthreshold * (1_f64 - voicing)));
                                self.thresholdR = fabs(inputSampleR);
                            }
                            self.muVaryR = (targetthreshold / fabs(inputSampleR));
                            self.muAttackR = sqrt(fabs(self.muSpeedBR));
                            self.muCoefficientBR =
                                (self.muCoefficientBR * (self.muAttackR - ((1) as f64)));
                            if (self.muVaryR < self.thresholdR) {
                                self.muCoefficientBR = (self.muCoefficientBR + targetthreshold);
                            } else {
                                self.muCoefficientBR = (self.muCoefficientBR + self.muVaryR);
                            }
                            self.muCoefficientBR = (self.muCoefficientBR / self.muAttackR);
                        } else {
                            self.thresholdR = targetthreshold;
                            self.muCoefficientBR = (self.muCoefficientBR
                                * ((self.muSpeedBR * self.muSpeedBR) - 1_f64));
                            self.muCoefficientBR = (self.muCoefficientBR + 1_f64);
                            self.muCoefficientBR =
                                (self.muCoefficientBR / (self.muSpeedBR * self.muSpeedBR));
                        }
                        self.muNewSpeedR = (self.muSpeedBR * (self.muSpeedBR - ((1) as f64)));
                        self.muNewSpeedR =
                            ((self.muNewSpeedR + fabs((inputSampleR * releaseR))) + fastestR);
                        self.muSpeedBR = (self.muNewSpeedR / self.muSpeedBR);
                        self.lastCoefficientAR = pow(self.muCoefficientBR, ((2) as f64));
                        self.mergedCoefficientsR = self.lastCoefficientBR;
                        self.mergedCoefficientsR += self.lastCoefficientAR;
                        self.lastCoefficientAR *= (1_f64 - lastCorrectionR);
                        self.lastCoefficientAR += (self.muCoefficientBR * lastCorrectionR);
                        self.lastCoefficientBR = self.lastCoefficientAR;
                        break 'sw1;
                    }
                    3 => {
                        if (fabs(inputSampleL) > self.thresholdL) {
                            if (inputSampleL > 0_f64) {
                                inputSampleL = ((inputSampleL * voicing)
                                    + (targetthreshold * (1_f64 - voicing)));
                                self.thresholdL = fabs(inputSampleL);
                            } else {
                                inputSampleL = ((inputSampleL * voicing)
                                    - (targetthreshold * (1_f64 - voicing)));
                                self.thresholdL = fabs(inputSampleL);
                            }
                            self.muVaryL = (targetthreshold / fabs(inputSampleL));
                            self.muAttackL = sqrt(fabs(self.muSpeedCL));
                            self.muCoefficientCL =
                                (self.muCoefficientCL * (self.muAttackL - ((1) as f64)));
                            if (self.muVaryL < self.thresholdL) {
                                self.muCoefficientCL = (self.muCoefficientCL + targetthreshold);
                            } else {
                                self.muCoefficientCL = (self.muCoefficientCL + self.muVaryL);
                            }
                            self.muCoefficientCL = (self.muCoefficientCL / self.muAttackL);
                        } else {
                            self.thresholdL = targetthreshold;
                            self.muCoefficientCL = (self.muCoefficientCL
                                * ((self.muSpeedCL * self.muSpeedCL) - 1_f64));
                            self.muCoefficientCL = (self.muCoefficientCL + 1_f64);
                            self.muCoefficientCL =
                                (self.muCoefficientCL / (self.muSpeedCL * self.muSpeedCL));
                        }
                        self.muNewSpeedL = (self.muSpeedCL * (self.muSpeedCL - ((1) as f64)));
                        self.muNewSpeedL =
                            ((self.muNewSpeedL + fabs((inputSampleL * releaseL))) + fastestL);
                        self.muSpeedCL = (self.muNewSpeedL / self.muSpeedCL);
                        self.lastCoefficientAL = pow(self.muCoefficientCL, ((2) as f64));
                        self.mergedCoefficientsL = self.lastCoefficientBL;
                        self.mergedCoefficientsL += self.lastCoefficientAL;
                        self.lastCoefficientAL *= (1_f64 - lastCorrectionL);
                        self.lastCoefficientAL += (self.muCoefficientCL * lastCorrectionL);
                        self.lastCoefficientBL = self.lastCoefficientAL;
                        if (fabs(inputSampleR) > self.thresholdR) {
                            if (inputSampleR > 0_f64) {
                                inputSampleR = ((inputSampleR * voicing)
                                    + (targetthreshold * (1_f64 - voicing)));
                                self.thresholdR = fabs(inputSampleR);
                            } else {
                                inputSampleR = ((inputSampleR * voicing)
                                    - (targetthreshold * (1_f64 - voicing)));
                                self.thresholdR = fabs(inputSampleR);
                            }
                            self.muVaryR = (targetthreshold / fabs(inputSampleR));
                            self.muAttackR = sqrt(fabs(self.muSpeedCR));
                            self.muCoefficientCR =
                                (self.muCoefficientCR * (self.muAttackR - ((1) as f64)));
                            if (self.muVaryR < self.thresholdR) {
                                self.muCoefficientCR = (self.muCoefficientCR + targetthreshold);
                            } else {
                                self.muCoefficientCR = (self.muCoefficientCR + self.muVaryR);
                            }
                            self.muCoefficientCR = (self.muCoefficientCR / self.muAttackR);
                        } else {
                            self.thresholdR = targetthreshold;
                            self.muCoefficientCR = (self.muCoefficientCR
                                * ((self.muSpeedCR * self.muSpeedCR) - 1_f64));
                            self.muCoefficientCR = (self.muCoefficientCR + 1_f64);
                            self.muCoefficientCR =
                                (self.muCoefficientCR / (self.muSpeedCR * self.muSpeedCR));
                        }
                        self.muNewSpeedR = (self.muSpeedCR * (self.muSpeedCR - ((1) as f64)));
                        self.muNewSpeedR =
                            ((self.muNewSpeedR + fabs((inputSampleR * releaseR))) + fastestR);
                        self.muSpeedCR = (self.muNewSpeedR / self.muSpeedCR);
                        self.lastCoefficientAR = pow(self.muCoefficientCR, ((2) as f64));
                        self.mergedCoefficientsR = self.lastCoefficientBR;
                        self.mergedCoefficientsR += self.lastCoefficientAR;
                        self.lastCoefficientAR *= (1_f64 - lastCorrectionR);
                        self.lastCoefficientAR += (self.muCoefficientCR * lastCorrectionR);
                        self.lastCoefficientBR = self.lastCoefficientAR;
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            self.count = self.count.wrapping_add(1);
            if self.fpFlip {
                if (fabs(inputSampleL) > self.thresholdBL) {
                    if (inputSampleL > 0_f64) {
                        inputSampleL =
                            ((inputSampleL * voicing) + (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBL = fabs(inputSampleL);
                    } else {
                        inputSampleL =
                            ((inputSampleL * voicing) - (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBL = fabs(inputSampleL);
                    }
                    self.muVaryL = (targetthreshold / fabs(inputSampleL));
                    self.muAttackL = sqrt(fabs(self.muSpeedDL));
                    self.muCoefficientDL = (self.muCoefficientDL * (self.muAttackL - 1_f64));
                    if (self.muVaryL < self.thresholdBL) {
                        self.muCoefficientDL = (self.muCoefficientDL + targetthreshold);
                    } else {
                        self.muCoefficientDL = (self.muCoefficientDL + self.muVaryL);
                    }
                    self.muCoefficientDL = (self.muCoefficientDL / self.muAttackL);
                } else {
                    self.thresholdBL = targetthreshold;
                    self.muCoefficientDL =
                        (self.muCoefficientDL * ((self.muSpeedDL * self.muSpeedDL) - 1_f64));
                    self.muCoefficientDL = (self.muCoefficientDL + 1_f64);
                    self.muCoefficientDL =
                        (self.muCoefficientDL / (self.muSpeedDL * self.muSpeedDL));
                }
                self.muNewSpeedL = (self.muSpeedDL * (self.muSpeedDL - ((1) as f64)));
                self.muNewSpeedL =
                    ((self.muNewSpeedL + fabs((inputSampleL * releaseL))) + fastestL);
                self.muSpeedDL = (self.muNewSpeedL / self.muSpeedDL);
                self.lastCoefficientCL = pow(self.muCoefficientEL, ((2) as f64));
                self.mergedCoefficientsL += self.lastCoefficientDL;
                self.mergedCoefficientsL += self.lastCoefficientCL;
                self.lastCoefficientCL *= (1_f64 - lastCorrectionL);
                self.lastCoefficientCL += (self.muCoefficientDL * lastCorrectionL);
                self.lastCoefficientDL = self.lastCoefficientCL;
                if (fabs(inputSampleR) > self.thresholdBR) {
                    if (inputSampleR > 0_f64) {
                        inputSampleR =
                            ((inputSampleR * voicing) + (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBR = fabs(inputSampleR);
                    } else {
                        inputSampleR =
                            ((inputSampleR * voicing) - (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBR = fabs(inputSampleR);
                    }
                    self.muVaryR = (targetthreshold / fabs(inputSampleR));
                    self.muAttackR = sqrt(fabs(self.muSpeedDR));
                    self.muCoefficientDR = (self.muCoefficientDR * (self.muAttackR - 1_f64));
                    if (self.muVaryR < self.thresholdBR) {
                        self.muCoefficientDR = (self.muCoefficientDR + targetthreshold);
                    } else {
                        self.muCoefficientDR = (self.muCoefficientDR + self.muVaryR);
                    }
                    self.muCoefficientDR = (self.muCoefficientDR / self.muAttackR);
                } else {
                    self.thresholdBR = targetthreshold;
                    self.muCoefficientDR =
                        (self.muCoefficientDR * ((self.muSpeedDR * self.muSpeedDR) - 1_f64));
                    self.muCoefficientDR = (self.muCoefficientDR + 1_f64);
                    self.muCoefficientDR =
                        (self.muCoefficientDR / (self.muSpeedDR * self.muSpeedDR));
                }
                self.muNewSpeedR = (self.muSpeedDR * (self.muSpeedDR - ((1) as f64)));
                self.muNewSpeedR =
                    ((self.muNewSpeedR + fabs((inputSampleR * releaseR))) + fastestR);
                self.muSpeedDR = (self.muNewSpeedR / self.muSpeedDR);
                self.lastCoefficientCR = pow(self.muCoefficientER, ((2) as f64));
                self.mergedCoefficientsR += self.lastCoefficientDR;
                self.mergedCoefficientsR += self.lastCoefficientCR;
                self.lastCoefficientCR *= (1_f64 - lastCorrectionR);
                self.lastCoefficientCR += (self.muCoefficientDR * lastCorrectionR);
                self.lastCoefficientDR = self.lastCoefficientCR;
            } else {
                if (fabs(inputSampleL) > self.thresholdBL) {
                    if (inputSampleL > 0_f64) {
                        inputSampleL =
                            ((inputSampleL * voicing) + (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBL = fabs(inputSampleL);
                    } else {
                        inputSampleL =
                            ((inputSampleL * voicing) - (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBL = fabs(inputSampleL);
                    }
                    self.muVaryL = (targetthreshold / fabs(inputSampleL));
                    self.muAttackL = sqrt(fabs(self.muSpeedEL));
                    self.muCoefficientEL = (self.muCoefficientEL * (self.muAttackL - 1_f64));
                    if (self.muVaryL < self.thresholdBL) {
                        self.muCoefficientEL = (self.muCoefficientEL + targetthreshold);
                    } else {
                        self.muCoefficientEL = (self.muCoefficientEL + self.muVaryL);
                    }
                    self.muCoefficientEL = (self.muCoefficientEL / self.muAttackL);
                } else {
                    self.thresholdBL = targetthreshold;
                    self.muCoefficientEL =
                        (self.muCoefficientEL * ((self.muSpeedEL * self.muSpeedEL) - 1_f64));
                    self.muCoefficientEL = (self.muCoefficientEL + 1_f64);
                    self.muCoefficientEL =
                        (self.muCoefficientEL / (self.muSpeedEL * self.muSpeedEL));
                }
                self.muNewSpeedL = (self.muSpeedEL * (self.muSpeedEL - ((1) as f64)));
                self.muNewSpeedL =
                    ((self.muNewSpeedL + fabs((inputSampleL * releaseL))) + fastestL);
                self.muSpeedEL = (self.muNewSpeedL / self.muSpeedEL);
                self.lastCoefficientCL = pow(self.muCoefficientEL, ((2) as f64));
                self.mergedCoefficientsL += self.lastCoefficientDL;
                self.mergedCoefficientsL += self.lastCoefficientCL;
                self.lastCoefficientCL *= (1_f64 - lastCorrectionL);
                self.lastCoefficientCL += (self.muCoefficientEL * lastCorrectionL);
                self.lastCoefficientDL = self.lastCoefficientCL;
                if (fabs(inputSampleR) > self.thresholdBR) {
                    if (inputSampleR > 0_f64) {
                        inputSampleR =
                            ((inputSampleR * voicing) + (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBR = fabs(inputSampleR);
                    } else {
                        inputSampleR =
                            ((inputSampleR * voicing) - (targetthreshold * (1_f64 - voicing)));
                        self.thresholdBR = fabs(inputSampleR);
                    }
                    self.muVaryR = (targetthreshold / fabs(inputSampleR));
                    self.muAttackR = sqrt(fabs(self.muSpeedER));
                    self.muCoefficientER = (self.muCoefficientER * (self.muAttackR - 1_f64));
                    if (self.muVaryR < self.thresholdBR) {
                        self.muCoefficientER = (self.muCoefficientER + targetthreshold);
                    } else {
                        self.muCoefficientER = (self.muCoefficientER + self.muVaryR);
                    }
                    self.muCoefficientER = (self.muCoefficientER / self.muAttackR);
                } else {
                    self.thresholdBR = targetthreshold;
                    self.muCoefficientER =
                        (self.muCoefficientER * ((self.muSpeedER * self.muSpeedER) - 1_f64));
                    self.muCoefficientER = (self.muCoefficientER + 1_f64);
                    self.muCoefficientER =
                        (self.muCoefficientER / (self.muSpeedER * self.muSpeedER));
                }
                self.muNewSpeedR = (self.muSpeedER * (self.muSpeedER - ((1) as f64)));
                self.muNewSpeedR =
                    ((self.muNewSpeedR + fabs((inputSampleR * releaseR))) + fastestR);
                self.muSpeedER = (self.muNewSpeedR / self.muSpeedER);
                self.lastCoefficientCR = pow(self.muCoefficientER, ((2) as f64));
                self.mergedCoefficientsR += self.lastCoefficientDR;
                self.mergedCoefficientsR += self.lastCoefficientCR;
                self.lastCoefficientCR *= (1_f64 - lastCorrectionR);
                self.lastCoefficientCR += (self.muCoefficientER * lastCorrectionR);
                self.lastCoefficientDR = self.lastCoefficientCR;
            }
            self.mergedCoefficientsL *= 0.25_f64;
            inputSampleL *= self.mergedCoefficientsL;
            self.mergedCoefficientsR *= 0.25_f64;
            inputSampleR *= self.mergedCoefficientsR;
            if (outMakeupGainL != 1_f64) {
                inputSampleL = (inputSampleL * outMakeupGainL);
            }
            if (outMakeupGainR != 1_f64) {
                inputSampleR = (inputSampleR * outMakeupGainR);
            }
            self.fpFlip = (!self.fpFlip);
            if (wet < 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
            }
            if (inputSampleL > 0.99899999999999999_f64) {
                inputSampleL = 0.99899999999999999_f64;
            }
            if (inputSampleL < (-0.99899999999999999_f64)) {
                inputSampleL = (-0.99899999999999999_f64);
            }
            if (inputSampleR > 0.99899999999999999_f64) {
                inputSampleR = 0.99899999999999999_f64;
            }
            if (inputSampleR < (-0.99899999999999999_f64)) {
                inputSampleR = (-0.99899999999999999_f64);
            }
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
