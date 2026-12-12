// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Pressure4: port of `libs/airwindows/src/{Pressure4.h, Pressure4.cpp, Pressure4Proc.cpp}` as shipped in Surge XT.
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

pub struct Pressure4 {
    pub base: AwBase,
    muVary: f64,
    muAttack: f64,
    muNewSpeed: f64,
    muSpeedA: f64,
    muSpeedB: f64,
    muCoefficientA: f64,
    muCoefficientB: f64,
    fpNShapeL: f64,
    fpNShapeR: f64,
    flip: bool,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl Pressure4 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Pressure4 {
            base: AwBase::new(4),
            muVary: 0.0,
            muAttack: 0.0,
            muNewSpeed: 0.0,
            muSpeedA: 0.0,
            muSpeedB: 0.0,
            muCoefficientA: 0.0,
            muCoefficientB: 0.0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            flip: false,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((0.20000000000000001_f64) as f32);
        self.C = ((1_f64) as f32);
        self.D = ((1_f64) as f32);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
        self.muSpeedA = ((10000) as f64);
        self.muSpeedB = ((10000) as f64);
        self.muCoefficientA = ((1) as f64);
        self.muCoefficientB = ((1) as f64);
        self.muVary = ((1) as f64);
        self.flip = false;
    }
}

impl AirWin for Pressure4 {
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
                    vst_strncpy(text, "Reaction Speed");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Mewiness");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Output");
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
                    self.base.float2string(
                        (((((if isExternal { extVal } else { self.C }) as f64) * 200_f64) - 100_f64)
                            as f32),
                        text,
                    );
                    break 'sw1;
                }
                3 => {
                    self.base
                        .db2string((if isExternal { extVal } else { self.D }), text);
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        'sw1: {
            let __sw = index;
            match __sw {
                2 => {
                    (*f) = (((v + 100_f64) / 200_f64) as f32);
                    break 'sw1;
                }
                3 => {
                    (*f) = string2db(str, ((v) as f32));
                    break 'sw1;
                }
                _ => {
                    (*f) = ((v / 100_f64) as f32);
                }
            }
        }
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return (index == 2);
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index == 3) {
            vst_strncpy(text, "dB");
        } else {
            vst_strncpy(text, "%");
        }
    }

    fn process_replacing(
        &mut self,
        inputs: [&[f32]; 2],
        outputs: [&mut [f32]; 2],
        mut sampleFrames: i32,
    ) {
        let [inputs0, inputs1] = inputs;
        let [outputs0, outputs1] = outputs;
        let mut inputL: usize = 0;
        let mut inputR: usize = 0;
        let mut outputL: usize = 0;
        let mut outputR: usize = 0;
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut threshold: f64 = (1_f64 - (((self.A) as f64) * 0.94999999999999996_f64));
        let mut muMakeupGain: f64 = (1_f64 / threshold);
        let mut release: f64 = (pow((1.28_f64 - ((self.B) as f64)), ((5) as f64)) * 32768_f64);
        release /= overallscale;
        let mut fastest: f64 = sqrt(release);
        let mut bridgerectifier: f64 = 0.0;
        let mut coefficient: f64 = 0.0;
        let mut inputSense: f64 = 0.0;
        let mut mewiness: f64 = ((((self.C) as f64) * 2_f64) - 1_f64);
        let mut unmewiness: f64 = 0.0;
        let mut outputGain: f64 = ((self.D) as f64);
        let mut positivemu: bool = false;
        if (mewiness >= ((0) as f64)) {
            positivemu = true;
            unmewiness = (1_f64 - mewiness);
        } else {
            positivemu = false;
            mewiness = (-mewiness);
            unmewiness = (1_f64 - mewiness);
        }
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[inputL]) as f64);
            inputSampleR = ((inputs1[inputR]) as f64);
            inputSampleL = (inputSampleL * muMakeupGain);
            inputSampleR = (inputSampleR * muMakeupGain);
            inputSense = fabs(inputSampleL);
            if (fabs(inputSampleR) > inputSense) {
                inputSense = fabs(inputSampleR);
            }
            if self.flip {
                if (inputSense > threshold) {
                    self.muVary = (threshold / inputSense);
                    self.muAttack = sqrt(fabs(self.muSpeedA));
                    self.muCoefficientA = (self.muCoefficientA * (self.muAttack - 1_f64));
                    if (self.muVary < threshold) {
                        self.muCoefficientA = (self.muCoefficientA + threshold);
                    } else {
                        self.muCoefficientA = (self.muCoefficientA + self.muVary);
                    }
                    self.muCoefficientA = (self.muCoefficientA / self.muAttack);
                } else {
                    self.muCoefficientA =
                        (self.muCoefficientA * ((self.muSpeedA * self.muSpeedA) - 1_f64));
                    self.muCoefficientA = (self.muCoefficientA + 1_f64);
                    self.muCoefficientA = (self.muCoefficientA / (self.muSpeedA * self.muSpeedA));
                }
                self.muNewSpeed = (self.muSpeedA * (self.muSpeedA - ((1) as f64)));
                self.muNewSpeed = ((self.muNewSpeed + fabs((inputSense * release))) + fastest);
                self.muSpeedA = (self.muNewSpeed / self.muSpeedA);
            } else {
                if (inputSense > threshold) {
                    self.muVary = (threshold / inputSense);
                    self.muAttack = sqrt(fabs(self.muSpeedB));
                    self.muCoefficientB = (self.muCoefficientB * (self.muAttack - ((1) as f64)));
                    if (self.muVary < threshold) {
                        self.muCoefficientB = (self.muCoefficientB + threshold);
                    } else {
                        self.muCoefficientB = (self.muCoefficientB + self.muVary);
                    }
                    self.muCoefficientB = (self.muCoefficientB / self.muAttack);
                } else {
                    self.muCoefficientB =
                        (self.muCoefficientB * ((self.muSpeedB * self.muSpeedB) - 1_f64));
                    self.muCoefficientB = (self.muCoefficientB + 1_f64);
                    self.muCoefficientB = (self.muCoefficientB / (self.muSpeedB * self.muSpeedB));
                }
                self.muNewSpeed = (self.muSpeedB * (self.muSpeedB - ((1) as f64)));
                self.muNewSpeed = ((self.muNewSpeed + fabs((inputSense * release))) + fastest);
                self.muSpeedB = (self.muNewSpeed / self.muSpeedB);
            }
            if self.flip {
                if positivemu {
                    coefficient = pow(self.muCoefficientA, ((2) as f64));
                } else {
                    coefficient = sqrt(self.muCoefficientA);
                }
                coefficient = ((coefficient * mewiness) + (self.muCoefficientA * unmewiness));
                inputSampleL *= coefficient;
                inputSampleR *= coefficient;
            } else {
                if positivemu {
                    coefficient = pow(self.muCoefficientB, ((2) as f64));
                } else {
                    coefficient = sqrt(self.muCoefficientB);
                }
                coefficient = ((coefficient * mewiness) + (self.muCoefficientB * unmewiness));
                inputSampleL *= coefficient;
                inputSampleR *= coefficient;
            }
            if (outputGain != 1_f64) {
                inputSampleL *= outputGain;
                inputSampleR *= outputGain;
            }
            bridgerectifier = fabs(inputSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1_f64;
            } else {
                bridgerectifier = sin(bridgerectifier);
            }
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = bridgerectifier;
            } else {
                inputSampleL = (-bridgerectifier);
            }
            bridgerectifier = fabs(inputSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1_f64;
            } else {
                bridgerectifier = sin(bridgerectifier);
            }
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = bridgerectifier;
            } else {
                inputSampleR = (-bridgerectifier);
            }
            outputs0[outputL] = ((inputSampleL) as f32);
            outputs1[outputR] = ((inputSampleR) as f32);
            inputL += 1;
            inputR += 1;
            outputL += 1;
            outputR += 1;
        }
    }
}
