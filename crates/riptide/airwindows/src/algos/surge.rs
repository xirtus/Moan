// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Surge: port of `libs/airwindows/src/{Surge.h, Surge.cpp, SurgeProc.cpp}` as shipped in Surge XT.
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

pub struct Surge {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    flip: bool,
    chaseA: f64,
    chaseB: f64,
    chaseC: f64,
    chaseD: f64,
    chaseMax: f64,
    A: f32,
    B: f32,
}

impl Surge {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Surge {
            base: AwBase::new(2),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            flip: false,
            chaseA: 0.0,
            chaseB: 0.0,
            chaseC: 0.0,
            chaseD: 0.0,
            chaseMax: 0.0,
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
        self.flip = true;
        self.chaseA = 0_f64;
        self.chaseB = 0_f64;
        self.chaseC = 0_f64;
        self.chaseD = 0_f64;
        self.chaseMax = 0_f64;
        self.A = ((0_f64) as f32);
        self.B = ((1_f64) as f32);
    }
}

impl AirWin for Surge {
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
                    vst_strncpy(text, "Amount");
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
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut chaseMax: f64 = 0_f64;
        let mut intensity: f64 =
            ((1_f64 - (pow((1_f64 - ((self.A) as f64)), ((2) as f64)))) * 0.69999999999999996_f64);
        let mut attack: f64 =
            (((intensity + 0.10000000000000001_f64) * 5.0000000000000001E-4_f64) / overallscale);
        let mut decay: f64 = (((intensity + 0.001_f64) * 5.0000000000000002E-5_f64) / overallscale);
        let mut wet: f64 = ((self.B) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut inputSense: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            inputSampleL *= 8_f64;
            inputSampleR *= 8_f64;
            inputSampleL *= intensity;
            inputSampleR *= intensity;
            inputSense = fabs(inputSampleL);
            if (fabs(inputSampleR) > inputSense) {
                inputSense = fabs(inputSampleR);
            }
            if (chaseMax < inputSense) {
                self.chaseA += attack;
            }
            if (chaseMax > inputSense) {
                self.chaseA -= decay;
            }
            if (self.chaseA > decay) {
                self.chaseA = decay;
            }
            if (self.chaseA < (-attack)) {
                self.chaseA = (-attack);
            }
            self.chaseB += (self.chaseA / overallscale);
            if (self.chaseB > decay) {
                self.chaseB = decay;
            }
            if (self.chaseB < (-attack)) {
                self.chaseB = (-attack);
            }
            self.chaseC += (self.chaseB / overallscale);
            if (self.chaseC > decay) {
                self.chaseC = decay;
            }
            if (self.chaseC < (-attack)) {
                self.chaseC = (-attack);
            }
            self.chaseD += (self.chaseC / overallscale);
            if (self.chaseD > 1_f64) {
                self.chaseD = 1_f64;
            }
            if (self.chaseD < 0_f64) {
                self.chaseD = 0_f64;
            }
            chaseMax = self.chaseA;
            if (chaseMax < self.chaseB) {
                chaseMax = self.chaseB;
            }
            if (chaseMax < self.chaseC) {
                chaseMax = self.chaseC;
            }
            if (chaseMax < self.chaseD) {
                chaseMax = self.chaseD;
            }
            inputSampleL *= chaseMax;
            inputSampleL = (drySampleL - (inputSampleL * intensity));
            inputSampleL = ((drySampleL * dry) + (inputSampleL * wet));
            inputSampleR *= chaseMax;
            inputSampleR = (drySampleR - (inputSampleR * intensity));
            inputSampleR = ((drySampleR * dry) + (inputSampleR * wet));
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
