// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows PyeWacket: port of `libs/airwindows/src/{PyeWacket.h, PyeWacket.cpp, PyeWacketProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 3;

pub struct Pyewacket {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    chase: f64,
    lastrectifierL: f64,
    lastrectifierR: f64,
    A: f32,
    B: f32,
    C: f32,
}

impl Pyewacket {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Pyewacket {
            base: AwBase::new(3),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            chase: 0.0,
            lastrectifierL: 0.0,
            lastrectifierR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.chase = 1_f64;
        self.lastrectifierL = 0_f64;
        self.lastrectifierR = 0_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Pyewacket {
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
                    vst_strncpy(text, "Input Gain");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Release");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Output Gain");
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
                        (((((if isExternal { extVal } else { self.A }) as f64) * 24_f64) - 12_f64)
                            as f32),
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
                        (((((if isExternal { extVal } else { self.C }) as f64) * 24_f64) - 12_f64)
                            as f32),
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

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        if (index == 1) {
            (*f) = ((v / 100_f64) as f32);
        } else {
            (*f) = (((v + 12_f64) / 24_f64) as f32);
        }
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return ((index == 0) || (index == 2));
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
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
        let mut in1: usize = 0;
        let mut in2: usize = 0;
        let mut out1: usize = 0;
        let mut out2: usize = 0;
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut fpOld: f64 = 0.6180339887498949_f64;
        let mut fpNew: f64 = (1_f64 - fpOld);
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut bridgerectifier: f64 = 0.0;
        let mut temprectifier: f64 = 0.0;
        let mut inputSense: f64 = 0.0;
        let mut inputGain: f64 = pow(10_f64, (((((self.A) as f64) * 24_f64) - 12_f64) / 20_f64));
        let mut attack: f64 =
            (((((self.B) as f64) + 0.5_f64) * 0.0060000000000000001_f64) / overallscale);
        let mut decay: f64 =
            (((((self.B) as f64) + 0.01_f64) * 4.0000000000000002E-4_f64) / overallscale);
        let mut outputGain: f64 = pow(10_f64, (((((self.C) as f64) * 24_f64) - 12_f64) / 20_f64));
        let mut wet: f64 = 0.0;
        let mut maxblur: f64 = 0.0;
        let mut blurdry: f64 = 0.0;
        let mut out: f64 = 0.0;
        let mut dry: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            if (inputGain != 1_f64) {
                inputSampleL *= inputGain;
                inputSampleR *= inputGain;
            }
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            inputSense = fabs(inputSampleL);
            if (fabs(inputSampleR) > inputSense) {
                inputSense = fabs(inputSampleR);
            }
            if (self.chase < inputSense) {
                self.chase += attack;
            }
            if (self.chase > 1_f64) {
                self.chase = 1_f64;
            }
            if (self.chase > inputSense) {
                self.chase -= decay;
            }
            if (self.chase < 0_f64) {
                self.chase = 0_f64;
            }
            out = {
                let __t = self.chase;
                wet = __t;
                __t
            };
            if (wet > 1_f64) {
                wet = 1_f64;
            }
            maxblur = (wet * fpNew);
            blurdry = (1_f64 - maxblur);
            if (out > fpOld) {
                out = (fpOld - (out - fpOld));
            }
            if (out < 0_f64) {
                out = 0_f64;
            }
            dry = (1_f64 - wet);
            if (inputSampleL > 1.5707963300000001_f64) {
                inputSampleL = 1.5707963300000001_f64;
            }
            if (inputSampleL < (-1.5707963300000001_f64)) {
                inputSampleL = (-1.5707963300000001_f64);
            }
            if (inputSampleR > 1.5707963300000001_f64) {
                inputSampleR = 1.5707963300000001_f64;
            }
            if (inputSampleR < (-1.5707963300000001_f64)) {
                inputSampleR = (-1.5707963300000001_f64);
            }
            bridgerectifier = fabs(inputSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            temprectifier = (((1) as f64) - cos(bridgerectifier));
            bridgerectifier = ((self.lastrectifierL * maxblur) + (temprectifier * blurdry));
            self.lastrectifierL = temprectifier;
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = ((inputSampleL * dry) + (bridgerectifier * out));
            } else {
                inputSampleL = ((inputSampleL * dry) - (bridgerectifier * out));
            }
            bridgerectifier = fabs(inputSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            temprectifier = (((1) as f64) - cos(bridgerectifier));
            bridgerectifier = ((self.lastrectifierR * maxblur) + (temprectifier * blurdry));
            self.lastrectifierR = temprectifier;
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = ((inputSampleR * dry) + (bridgerectifier * out));
            } else {
                inputSampleR = ((inputSampleR * dry) - (bridgerectifier * out));
            }
            if (outputGain != 1_f64) {
                inputSampleL *= outputGain;
                inputSampleR *= outputGain;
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
