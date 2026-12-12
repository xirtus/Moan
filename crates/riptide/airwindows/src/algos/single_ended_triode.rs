// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows SingleEndedTriode: port of `libs/airwindows/src/{SingleEndedTriode.h, SingleEndedTriode.cpp, SingleEndedTriodeProc.cpp}` as shipped in Surge XT.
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

pub struct SingleEndedTriode {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    postsine: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl SingleEndedTriode {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(SingleEndedTriode {
            base: AwBase::new(4),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            postsine: 0.0,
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
        self.B = ((0_f64) as f32);
        self.C = ((0_f64) as f32);
        self.D = ((1_f64) as f32);
        self.postsine = sin(0.5_f64);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for SingleEndedTriode {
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
                    vst_strncpy(text, "Drive");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Class AB");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Class B");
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
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.C }) as f64) * 100_f64) as f32),
                        text,
                    );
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
        vst_strncpy(text, "%");
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        (*f) = ((v / 100_f64) as f32);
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
        let mut intensity: f64 = (pow(((self.A) as f64), ((2) as f64)) * 8_f64);
        let mut triode: f64 = intensity;
        intensity += 0.001_f64;
        let mut softcrossover: f64 = (pow(((self.B) as f64), ((3) as f64)) / 8_f64);
        let mut hardcrossover: f64 = (pow(((self.C) as f64), ((7) as f64)) / 8_f64);
        let mut wet: f64 = ((self.D) as f64);
        let mut dry: f64 = (1_f64 - wet);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            if (triode > 0_f64) {
                inputSampleL *= intensity;
                inputSampleR *= intensity;
                inputSampleL -= 0.5_f64;
                inputSampleR -= 0.5_f64;
                let mut bridgerectifier: f64 = fabs(inputSampleL);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleL > ((0) as f64)) {
                    inputSampleL = bridgerectifier;
                } else {
                    inputSampleL = (-bridgerectifier);
                }
                bridgerectifier = fabs(inputSampleR);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleR > ((0) as f64)) {
                    inputSampleR = bridgerectifier;
                } else {
                    inputSampleR = (-bridgerectifier);
                }
                inputSampleL += self.postsine;
                inputSampleR += self.postsine;
                inputSampleL /= intensity;
                inputSampleR /= intensity;
            }
            if (softcrossover > 0_f64) {
                let mut bridgerectifier: f64 = fabs(inputSampleL);
                if (bridgerectifier > 0_f64) {
                    bridgerectifier -= (softcrossover * (bridgerectifier + sqrt(bridgerectifier)));
                }
                if (bridgerectifier < 0_f64) {
                    bridgerectifier = ((0) as f64);
                }
                if (inputSampleL > 0_f64) {
                    inputSampleL = bridgerectifier;
                } else {
                    inputSampleL = (-bridgerectifier);
                }
                bridgerectifier = fabs(inputSampleR);
                if (bridgerectifier > 0_f64) {
                    bridgerectifier -= (softcrossover * (bridgerectifier + sqrt(bridgerectifier)));
                }
                if (bridgerectifier < 0_f64) {
                    bridgerectifier = ((0) as f64);
                }
                if (inputSampleR > 0_f64) {
                    inputSampleR = bridgerectifier;
                } else {
                    inputSampleR = (-bridgerectifier);
                }
            }
            if (hardcrossover > 0_f64) {
                let mut bridgerectifier: f64 = fabs(inputSampleL);
                bridgerectifier -= hardcrossover;
                if (bridgerectifier < 0_f64) {
                    bridgerectifier = 0_f64;
                }
                if (inputSampleL > 0_f64) {
                    inputSampleL = bridgerectifier;
                } else {
                    inputSampleL = (-bridgerectifier);
                }
                bridgerectifier = fabs(inputSampleR);
                bridgerectifier -= hardcrossover;
                if (bridgerectifier < 0_f64) {
                    bridgerectifier = 0_f64;
                }
                if (inputSampleR > 0_f64) {
                    inputSampleR = bridgerectifier;
                } else {
                    inputSampleR = (-bridgerectifier);
                }
            }
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * dry));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * dry));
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
