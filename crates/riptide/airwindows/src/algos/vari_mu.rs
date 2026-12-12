// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows VariMu: port of `libs/airwindows/src/{VariMu.h, VariMu.cpp, VariMuProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 4;

pub struct VariMu {
    pub base: AwBase,
    muVaryL: f64,
    muAttackL: f64,
    muNewSpeedL: f64,
    muSpeedAL: f64,
    muSpeedBL: f64,
    muCoefficientAL: f64,
    muCoefficientBL: f64,
    previousL: f64,
    muVaryR: f64,
    muAttackR: f64,
    muNewSpeedR: f64,
    muSpeedAR: f64,
    muSpeedBR: f64,
    muCoefficientAR: f64,
    muCoefficientBR: f64,
    previousR: f64,
    flip: bool,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl VariMu {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(VariMu {
            base: AwBase::new(4),
            muVaryL: 0.0,
            muAttackL: 0.0,
            muNewSpeedL: 0.0,
            muSpeedAL: 0.0,
            muSpeedBL: 0.0,
            muCoefficientAL: 0.0,
            muCoefficientBL: 0.0,
            previousL: 0.0,
            muVaryR: 0.0,
            muAttackR: 0.0,
            muNewSpeedR: 0.0,
            muSpeedAR: 0.0,
            muSpeedBR: 0.0,
            muCoefficientAR: 0.0,
            muCoefficientBR: 0.0,
            previousR: 0.0,
            flip: false,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.muSpeedAL = ((10000) as f64);
        self.muSpeedBL = ((10000) as f64);
        self.muCoefficientAL = ((1) as f64);
        self.muCoefficientBL = ((1) as f64);
        self.muVaryL = ((1) as f64);
        self.previousL = 0_f64;
        self.muSpeedAR = ((10000) as f64);
        self.muSpeedBR = ((10000) as f64);
        self.muCoefficientAR = ((1) as f64);
        self.muCoefficientBR = ((1) as f64);
        self.muVaryR = ((1) as f64);
        self.previousR = 0_f64;
        self.flip = false;
        self.A = ((0_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((1_f64) as f32);
        self.D = ((1_f64) as f32);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for VariMu {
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
                2 => {
                    self.C = value;
                    break 'sw1;
                }
                3 => {
                    self.D = value;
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
                2 => {
                    return self.C;
                    break 'sw1;
                }
                3 => {
                    return self.D;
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
                    vst_strncpy(text, "Amount");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Speed");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                3 => {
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
                2 => {
                    self.base
                        .db2string((if isExternal { extVal } else { self.C }), text);
                    break 'sw1;
                }
                3 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.D }) as f64) * 100_f64) as f32),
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
        if (index == 2) {
            vst_strncpy(text, "dB");
        } else {
            vst_strncpy(text, "%");
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        if (index == 2) {
            (*f) = string2db(str, ((v) as f32));
        } else {
            (*f) = ((v / 100_f64) as f32);
        }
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
        let mut overallscale: f64 = 2_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut threshold: f64 =
            (1.0009999999999999_f64 - (1_f64 - pow((1_f64 - ((self.A) as f64)), ((3) as f64))));
        let mut muMakeupGain: f64 = sqrt((1_f64 / threshold));
        muMakeupGain = ((muMakeupGain + sqrt(muMakeupGain)) / 2_f64);
        muMakeupGain = sqrt(muMakeupGain);
        let mut outGain: f64 = sqrt(muMakeupGain);
        let mut release: f64 =
            (pow((1.1499999999999999_f64 - ((self.B) as f64)), ((5) as f64)) * 32768_f64);
        release /= overallscale;
        let mut fastest: f64 = sqrt(release);
        let mut coefficient: f64 = 0.0;
        let mut output: f64 = (outGain * ((self.C) as f64));
        let mut wet: f64 = ((self.D) as f64);
        let mut squaredSampleL: f64 = 0.0;
        let mut squaredSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            if (fabs(inputSampleL) > fabs(self.previousL)) {
                squaredSampleL = (self.previousL * self.previousL);
            } else {
                squaredSampleL = (inputSampleL * inputSampleL);
            }
            self.previousL = inputSampleL;
            inputSampleL *= muMakeupGain;
            if (fabs(inputSampleR) > fabs(self.previousR)) {
                squaredSampleR = (self.previousR * self.previousR);
            } else {
                squaredSampleR = (inputSampleR * inputSampleR);
            }
            self.previousR = inputSampleR;
            inputSampleR *= muMakeupGain;
            if self.flip {
                if (fabs(squaredSampleL) > threshold) {
                    self.muVaryL = (threshold / fabs(squaredSampleL));
                    self.muAttackL = sqrt(fabs(self.muSpeedAL));
                    self.muCoefficientAL = (self.muCoefficientAL * (self.muAttackL - 1_f64));
                    if (self.muVaryL < threshold) {
                        self.muCoefficientAL = (self.muCoefficientAL + threshold);
                    } else {
                        self.muCoefficientAL = (self.muCoefficientAL + self.muVaryL);
                    }
                    self.muCoefficientAL = (self.muCoefficientAL / self.muAttackL);
                } else {
                    self.muCoefficientAL =
                        (self.muCoefficientAL * ((self.muSpeedAL * self.muSpeedAL) - 1_f64));
                    self.muCoefficientAL = (self.muCoefficientAL + 1_f64);
                    self.muCoefficientAL =
                        (self.muCoefficientAL / (self.muSpeedAL * self.muSpeedAL));
                }
                self.muNewSpeedL = (self.muSpeedAL * (self.muSpeedAL - ((1) as f64)));
                self.muNewSpeedL =
                    ((self.muNewSpeedL + fabs((squaredSampleL * release))) + fastest);
                self.muSpeedAL = (self.muNewSpeedL / self.muSpeedAL);
            } else {
                if (fabs(squaredSampleL) > threshold) {
                    self.muVaryL = (threshold / fabs(squaredSampleL));
                    self.muAttackL = sqrt(fabs(self.muSpeedBL));
                    self.muCoefficientBL = (self.muCoefficientBL * (self.muAttackL - ((1) as f64)));
                    if (self.muVaryL < threshold) {
                        self.muCoefficientBL = (self.muCoefficientBL + threshold);
                    } else {
                        self.muCoefficientBL = (self.muCoefficientBL + self.muVaryL);
                    }
                    self.muCoefficientBL = (self.muCoefficientBL / self.muAttackL);
                } else {
                    self.muCoefficientBL =
                        (self.muCoefficientBL * ((self.muSpeedBL * self.muSpeedBL) - 1_f64));
                    self.muCoefficientBL = (self.muCoefficientBL + 1_f64);
                    self.muCoefficientBL =
                        (self.muCoefficientBL / (self.muSpeedBL * self.muSpeedBL));
                }
                self.muNewSpeedL = (self.muSpeedBL * (self.muSpeedBL - ((1) as f64)));
                self.muNewSpeedL =
                    ((self.muNewSpeedL + fabs((squaredSampleL * release))) + fastest);
                self.muSpeedBL = (self.muNewSpeedL / self.muSpeedBL);
            }
            if self.flip {
                if (fabs(squaredSampleR) > threshold) {
                    self.muVaryR = (threshold / fabs(squaredSampleR));
                    self.muAttackR = sqrt(fabs(self.muSpeedAR));
                    self.muCoefficientAR = (self.muCoefficientAR * (self.muAttackR - 1_f64));
                    if (self.muVaryR < threshold) {
                        self.muCoefficientAR = (self.muCoefficientAR + threshold);
                    } else {
                        self.muCoefficientAR = (self.muCoefficientAR + self.muVaryR);
                    }
                    self.muCoefficientAR = (self.muCoefficientAR / self.muAttackR);
                } else {
                    self.muCoefficientAR =
                        (self.muCoefficientAR * ((self.muSpeedAR * self.muSpeedAR) - 1_f64));
                    self.muCoefficientAR = (self.muCoefficientAR + 1_f64);
                    self.muCoefficientAR =
                        (self.muCoefficientAR / (self.muSpeedAR * self.muSpeedAR));
                }
                self.muNewSpeedR = (self.muSpeedAR * (self.muSpeedAR - ((1) as f64)));
                self.muNewSpeedR =
                    ((self.muNewSpeedR + fabs((squaredSampleR * release))) + fastest);
                self.muSpeedAR = (self.muNewSpeedR / self.muSpeedAR);
            } else {
                if (fabs(squaredSampleR) > threshold) {
                    self.muVaryR = (threshold / fabs(squaredSampleR));
                    self.muAttackR = sqrt(fabs(self.muSpeedBR));
                    self.muCoefficientBR = (self.muCoefficientBR * (self.muAttackR - ((1) as f64)));
                    if (self.muVaryR < threshold) {
                        self.muCoefficientBR = (self.muCoefficientBR + threshold);
                    } else {
                        self.muCoefficientBR = (self.muCoefficientBR + self.muVaryR);
                    }
                    self.muCoefficientBR = (self.muCoefficientBR / self.muAttackR);
                } else {
                    self.muCoefficientBR =
                        (self.muCoefficientBR * ((self.muSpeedBR * self.muSpeedBR) - 1_f64));
                    self.muCoefficientBR = (self.muCoefficientBR + 1_f64);
                    self.muCoefficientBR =
                        (self.muCoefficientBR / (self.muSpeedBR * self.muSpeedBR));
                }
                self.muNewSpeedR = (self.muSpeedBR * (self.muSpeedBR - ((1) as f64)));
                self.muNewSpeedR =
                    ((self.muNewSpeedR + fabs((squaredSampleR * release))) + fastest);
                self.muSpeedBR = (self.muNewSpeedR / self.muSpeedBR);
            }
            if self.flip {
                coefficient =
                    ((self.muCoefficientAL + pow(self.muCoefficientAL, ((2) as f64))) / 2_f64);
                inputSampleL *= coefficient;
                coefficient =
                    ((self.muCoefficientAR + pow(self.muCoefficientAR, ((2) as f64))) / 2_f64);
                inputSampleR *= coefficient;
            } else {
                coefficient =
                    ((self.muCoefficientBL + pow(self.muCoefficientBL, ((2) as f64))) / 2_f64);
                inputSampleL *= coefficient;
                coefficient =
                    ((self.muCoefficientBR + pow(self.muCoefficientBR, ((2) as f64))) / 2_f64);
                inputSampleR *= coefficient;
            }
            self.flip = (!self.flip);
            if (output < 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
            }
            if (wet < 1_f64) {
                inputSampleL = ((drySampleL * (1_f64 - wet)) + (inputSampleL * wet));
                inputSampleR = ((drySampleR * (1_f64 - wet)) + (inputSampleR * wet));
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
