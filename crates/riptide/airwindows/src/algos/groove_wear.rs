// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows GrooveWear: port of `libs/airwindows/src/{GrooveWear.h, GrooveWear.cpp, GrooveWearProc.cpp}` as shipped in Surge XT.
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

pub struct GrooveWear {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    aMidL: [f64; 21],
    aMidPrevL: f64,
    bMidL: [f64; 21],
    bMidPrevL: f64,
    cMidL: [f64; 21],
    cMidPrevL: f64,
    dMidL: [f64; 21],
    dMidPrevL: f64,
    aMidR: [f64; 21],
    aMidPrevR: f64,
    bMidR: [f64; 21],
    bMidPrevR: f64,
    cMidR: [f64; 21],
    cMidPrevR: f64,
    dMidR: [f64; 21],
    dMidPrevR: f64,
    fMid: [f64; 21],
    A: f32,
    B: f32,
}

impl GrooveWear {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(GrooveWear {
            base: AwBase::new(2),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            aMidL: [0.0; 21],
            aMidPrevL: 0.0,
            bMidL: [0.0; 21],
            bMidPrevL: 0.0,
            cMidL: [0.0; 21],
            cMidPrevL: 0.0,
            dMidL: [0.0; 21],
            dMidPrevL: 0.0,
            aMidR: [0.0; 21],
            aMidPrevR: 0.0,
            bMidR: [0.0; 21],
            bMidPrevR: 0.0,
            cMidR: [0.0; 21],
            cMidPrevR: 0.0,
            dMidR: [0.0; 21],
            dMidPrevR: 0.0,
            fMid: [0.0; 21],
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.064000000000000001_f64) as f32);
        self.B = ((1_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 21) {
                self.aMidL[(count) as usize] = 0_f64;
                self.bMidL[(count) as usize] = 0_f64;
                self.cMidL[(count) as usize] = 0_f64;
                self.dMidL[(count) as usize] = 0_f64;
                self.aMidR[(count) as usize] = 0_f64;
                self.bMidR[(count) as usize] = 0_f64;
                self.cMidR[(count) as usize] = 0_f64;
                self.dMidR[(count) as usize] = 0_f64;
                self.fMid[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.aMidPrevL = 0_f64;
        self.bMidPrevL = 0_f64;
        self.cMidPrevL = 0_f64;
        self.dMidPrevL = 0_f64;
        self.aMidPrevR = 0_f64;
        self.bMidPrevR = 0_f64;
        self.cMidPrevR = 0_f64;
        self.dMidPrevR = 0_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for GrooveWear {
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
        let mut overallscale: f64 = ((pow(((self.A) as f64), ((2) as f64)) * 19_f64) + 1_f64);
        let mut gain: f64 = overallscale;
        if (gain > 1_f64) {
            self.fMid[0] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[0] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[1] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[1] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[2] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[2] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[3] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[3] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[4] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[4] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[5] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[5] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[6] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[6] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[7] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[7] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[8] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[8] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[9] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[9] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[10] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[10] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[11] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[11] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[12] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[12] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[13] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[13] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[14] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[14] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[15] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[15] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[16] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[16] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[17] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[17] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[18] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[18] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[19] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[19] = gain;
            gain = 0_f64;
        }
        if (overallscale < 1_f64) {
            overallscale = 1_f64;
        }
        self.fMid[0] /= overallscale;
        self.fMid[1] /= overallscale;
        self.fMid[2] /= overallscale;
        self.fMid[3] /= overallscale;
        self.fMid[4] /= overallscale;
        self.fMid[5] /= overallscale;
        self.fMid[6] /= overallscale;
        self.fMid[7] /= overallscale;
        self.fMid[8] /= overallscale;
        self.fMid[9] /= overallscale;
        self.fMid[10] /= overallscale;
        self.fMid[11] /= overallscale;
        self.fMid[12] /= overallscale;
        self.fMid[13] /= overallscale;
        self.fMid[14] /= overallscale;
        self.fMid[15] /= overallscale;
        self.fMid[16] /= overallscale;
        self.fMid[17] /= overallscale;
        self.fMid[18] /= overallscale;
        self.fMid[19] /= overallscale;
        let mut accumulatorSampleL: f64 = 0.0;
        let mut correctionL: f64 = 0.0;
        let mut accumulatorSampleR: f64 = 0.0;
        let mut correctionR: f64 = 0.0;
        let mut aWet: f64 = 1_f64;
        let mut bWet: f64 = 1_f64;
        let mut cWet: f64 = 1_f64;
        let mut dWet: f64 = (((self.B) as f64) * 4_f64);
        if (dWet < 1_f64) {
            aWet = dWet;
            bWet = 0_f64;
            cWet = 0_f64;
            dWet = 0_f64;
        } else if (dWet < 2_f64) {
            bWet = (dWet - 1_f64);
            cWet = 0_f64;
            dWet = 0_f64;
        } else if (dWet < 3_f64) {
            cWet = (dWet - 2_f64);
            dWet = 0_f64;
        } else {
            dWet -= 3_f64;
        }
        aWet *= 0.5_f64;
        bWet *= 0.5_f64;
        cWet *= 0.5_f64;
        dWet *= 0.5_f64;
        let mut aDry: f64 = (1_f64 - aWet);
        let mut bDry: f64 = (1_f64 - bWet);
        let mut cDry: f64 = (1_f64 - cWet);
        let mut dDry: f64 = (1_f64 - dWet);
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            if (aWet > 0_f64) {
                self.aMidL[19] = self.aMidL[18];
                self.aMidL[18] = self.aMidL[17];
                self.aMidL[17] = self.aMidL[16];
                self.aMidL[16] = self.aMidL[15];
                self.aMidL[15] = self.aMidL[14];
                self.aMidL[14] = self.aMidL[13];
                self.aMidL[13] = self.aMidL[12];
                self.aMidL[12] = self.aMidL[11];
                self.aMidL[11] = self.aMidL[10];
                self.aMidL[10] = self.aMidL[9];
                self.aMidL[9] = self.aMidL[8];
                self.aMidL[8] = self.aMidL[7];
                self.aMidL[7] = self.aMidL[6];
                self.aMidL[6] = self.aMidL[5];
                self.aMidL[5] = self.aMidL[4];
                self.aMidL[4] = self.aMidL[3];
                self.aMidL[3] = self.aMidL[2];
                self.aMidL[2] = self.aMidL[1];
                self.aMidL[1] = self.aMidL[0];
                self.aMidL[0] = {
                    let __t = (inputSampleL - self.aMidPrevL);
                    accumulatorSampleL = __t;
                    __t
                };
                accumulatorSampleL *= self.fMid[0];
                accumulatorSampleL += (self.aMidL[1] * self.fMid[1]);
                accumulatorSampleL += (self.aMidL[2] * self.fMid[2]);
                accumulatorSampleL += (self.aMidL[3] * self.fMid[3]);
                accumulatorSampleL += (self.aMidL[4] * self.fMid[4]);
                accumulatorSampleL += (self.aMidL[5] * self.fMid[5]);
                accumulatorSampleL += (self.aMidL[6] * self.fMid[6]);
                accumulatorSampleL += (self.aMidL[7] * self.fMid[7]);
                accumulatorSampleL += (self.aMidL[8] * self.fMid[8]);
                accumulatorSampleL += (self.aMidL[9] * self.fMid[9]);
                accumulatorSampleL += (self.aMidL[10] * self.fMid[10]);
                accumulatorSampleL += (self.aMidL[11] * self.fMid[11]);
                accumulatorSampleL += (self.aMidL[12] * self.fMid[12]);
                accumulatorSampleL += (self.aMidL[13] * self.fMid[13]);
                accumulatorSampleL += (self.aMidL[14] * self.fMid[14]);
                accumulatorSampleL += (self.aMidL[15] * self.fMid[15]);
                accumulatorSampleL += (self.aMidL[16] * self.fMid[16]);
                accumulatorSampleL += (self.aMidL[17] * self.fMid[17]);
                accumulatorSampleL += (self.aMidL[18] * self.fMid[18]);
                accumulatorSampleL += (self.aMidL[19] * self.fMid[19]);
                correctionL = ((inputSampleL - self.aMidPrevL) - accumulatorSampleL);
                self.aMidPrevL = inputSampleL;
                inputSampleL -= correctionL;
                inputSampleL = ((inputSampleL * aWet) + (drySampleL * aDry));
                drySampleL = inputSampleL;
                self.aMidR[19] = self.aMidR[18];
                self.aMidR[18] = self.aMidR[17];
                self.aMidR[17] = self.aMidR[16];
                self.aMidR[16] = self.aMidR[15];
                self.aMidR[15] = self.aMidR[14];
                self.aMidR[14] = self.aMidR[13];
                self.aMidR[13] = self.aMidR[12];
                self.aMidR[12] = self.aMidR[11];
                self.aMidR[11] = self.aMidR[10];
                self.aMidR[10] = self.aMidR[9];
                self.aMidR[9] = self.aMidR[8];
                self.aMidR[8] = self.aMidR[7];
                self.aMidR[7] = self.aMidR[6];
                self.aMidR[6] = self.aMidR[5];
                self.aMidR[5] = self.aMidR[4];
                self.aMidR[4] = self.aMidR[3];
                self.aMidR[3] = self.aMidR[2];
                self.aMidR[2] = self.aMidR[1];
                self.aMidR[1] = self.aMidR[0];
                self.aMidR[0] = {
                    let __t = (inputSampleR - self.aMidPrevR);
                    accumulatorSampleR = __t;
                    __t
                };
                accumulatorSampleR *= self.fMid[0];
                accumulatorSampleR += (self.aMidR[1] * self.fMid[1]);
                accumulatorSampleR += (self.aMidR[2] * self.fMid[2]);
                accumulatorSampleR += (self.aMidR[3] * self.fMid[3]);
                accumulatorSampleR += (self.aMidR[4] * self.fMid[4]);
                accumulatorSampleR += (self.aMidR[5] * self.fMid[5]);
                accumulatorSampleR += (self.aMidR[6] * self.fMid[6]);
                accumulatorSampleR += (self.aMidR[7] * self.fMid[7]);
                accumulatorSampleR += (self.aMidR[8] * self.fMid[8]);
                accumulatorSampleR += (self.aMidR[9] * self.fMid[9]);
                accumulatorSampleR += (self.aMidR[10] * self.fMid[10]);
                accumulatorSampleR += (self.aMidR[11] * self.fMid[11]);
                accumulatorSampleR += (self.aMidR[12] * self.fMid[12]);
                accumulatorSampleR += (self.aMidR[13] * self.fMid[13]);
                accumulatorSampleR += (self.aMidR[14] * self.fMid[14]);
                accumulatorSampleR += (self.aMidR[15] * self.fMid[15]);
                accumulatorSampleR += (self.aMidR[16] * self.fMid[16]);
                accumulatorSampleR += (self.aMidR[17] * self.fMid[17]);
                accumulatorSampleR += (self.aMidR[18] * self.fMid[18]);
                accumulatorSampleR += (self.aMidR[19] * self.fMid[19]);
                correctionR = ((inputSampleR - self.aMidPrevR) - accumulatorSampleR);
                self.aMidPrevR = inputSampleR;
                inputSampleR -= correctionR;
                inputSampleR = ((inputSampleR * aWet) + (drySampleR * aDry));
                drySampleR = inputSampleR;
            }
            if (bWet > 0_f64) {
                self.bMidL[19] = self.bMidL[18];
                self.bMidL[18] = self.bMidL[17];
                self.bMidL[17] = self.bMidL[16];
                self.bMidL[16] = self.bMidL[15];
                self.bMidL[15] = self.bMidL[14];
                self.bMidL[14] = self.bMidL[13];
                self.bMidL[13] = self.bMidL[12];
                self.bMidL[12] = self.bMidL[11];
                self.bMidL[11] = self.bMidL[10];
                self.bMidL[10] = self.bMidL[9];
                self.bMidL[9] = self.bMidL[8];
                self.bMidL[8] = self.bMidL[7];
                self.bMidL[7] = self.bMidL[6];
                self.bMidL[6] = self.bMidL[5];
                self.bMidL[5] = self.bMidL[4];
                self.bMidL[4] = self.bMidL[3];
                self.bMidL[3] = self.bMidL[2];
                self.bMidL[2] = self.bMidL[1];
                self.bMidL[1] = self.bMidL[0];
                self.bMidL[0] = {
                    let __t = (inputSampleL - self.bMidPrevL);
                    accumulatorSampleL = __t;
                    __t
                };
                accumulatorSampleL *= self.fMid[0];
                accumulatorSampleL += (self.bMidL[1] * self.fMid[1]);
                accumulatorSampleL += (self.bMidL[2] * self.fMid[2]);
                accumulatorSampleL += (self.bMidL[3] * self.fMid[3]);
                accumulatorSampleL += (self.bMidL[4] * self.fMid[4]);
                accumulatorSampleL += (self.bMidL[5] * self.fMid[5]);
                accumulatorSampleL += (self.bMidL[6] * self.fMid[6]);
                accumulatorSampleL += (self.bMidL[7] * self.fMid[7]);
                accumulatorSampleL += (self.bMidL[8] * self.fMid[8]);
                accumulatorSampleL += (self.bMidL[9] * self.fMid[9]);
                accumulatorSampleL += (self.bMidL[10] * self.fMid[10]);
                accumulatorSampleL += (self.bMidL[11] * self.fMid[11]);
                accumulatorSampleL += (self.bMidL[12] * self.fMid[12]);
                accumulatorSampleL += (self.bMidL[13] * self.fMid[13]);
                accumulatorSampleL += (self.bMidL[14] * self.fMid[14]);
                accumulatorSampleL += (self.bMidL[15] * self.fMid[15]);
                accumulatorSampleL += (self.bMidL[16] * self.fMid[16]);
                accumulatorSampleL += (self.bMidL[17] * self.fMid[17]);
                accumulatorSampleL += (self.bMidL[18] * self.fMid[18]);
                accumulatorSampleL += (self.bMidL[19] * self.fMid[19]);
                correctionL = ((inputSampleL - self.bMidPrevL) - accumulatorSampleL);
                self.bMidPrevL = inputSampleL;
                inputSampleL -= correctionL;
                inputSampleL = ((inputSampleL * bWet) + (drySampleL * bDry));
                drySampleL = inputSampleL;
                self.bMidR[19] = self.bMidR[18];
                self.bMidR[18] = self.bMidR[17];
                self.bMidR[17] = self.bMidR[16];
                self.bMidR[16] = self.bMidR[15];
                self.bMidR[15] = self.bMidR[14];
                self.bMidR[14] = self.bMidR[13];
                self.bMidR[13] = self.bMidR[12];
                self.bMidR[12] = self.bMidR[11];
                self.bMidR[11] = self.bMidR[10];
                self.bMidR[10] = self.bMidR[9];
                self.bMidR[9] = self.bMidR[8];
                self.bMidR[8] = self.bMidR[7];
                self.bMidR[7] = self.bMidR[6];
                self.bMidR[6] = self.bMidR[5];
                self.bMidR[5] = self.bMidR[4];
                self.bMidR[4] = self.bMidR[3];
                self.bMidR[3] = self.bMidR[2];
                self.bMidR[2] = self.bMidR[1];
                self.bMidR[1] = self.bMidR[0];
                self.bMidR[0] = {
                    let __t = (inputSampleR - self.bMidPrevR);
                    accumulatorSampleR = __t;
                    __t
                };
                accumulatorSampleR *= self.fMid[0];
                accumulatorSampleR += (self.bMidR[1] * self.fMid[1]);
                accumulatorSampleR += (self.bMidR[2] * self.fMid[2]);
                accumulatorSampleR += (self.bMidR[3] * self.fMid[3]);
                accumulatorSampleR += (self.bMidR[4] * self.fMid[4]);
                accumulatorSampleR += (self.bMidR[5] * self.fMid[5]);
                accumulatorSampleR += (self.bMidR[6] * self.fMid[6]);
                accumulatorSampleR += (self.bMidR[7] * self.fMid[7]);
                accumulatorSampleR += (self.bMidR[8] * self.fMid[8]);
                accumulatorSampleR += (self.bMidR[9] * self.fMid[9]);
                accumulatorSampleR += (self.bMidR[10] * self.fMid[10]);
                accumulatorSampleR += (self.bMidR[11] * self.fMid[11]);
                accumulatorSampleR += (self.bMidR[12] * self.fMid[12]);
                accumulatorSampleR += (self.bMidR[13] * self.fMid[13]);
                accumulatorSampleR += (self.bMidR[14] * self.fMid[14]);
                accumulatorSampleR += (self.bMidR[15] * self.fMid[15]);
                accumulatorSampleR += (self.bMidR[16] * self.fMid[16]);
                accumulatorSampleR += (self.bMidR[17] * self.fMid[17]);
                accumulatorSampleR += (self.bMidR[18] * self.fMid[18]);
                accumulatorSampleR += (self.bMidR[19] * self.fMid[19]);
                correctionR = ((inputSampleR - self.bMidPrevR) - accumulatorSampleR);
                self.bMidPrevR = inputSampleR;
                inputSampleR -= correctionR;
                inputSampleR = ((inputSampleR * bWet) + (drySampleR * bDry));
                drySampleR = inputSampleR;
            }
            if (cWet > 0_f64) {
                self.cMidL[19] = self.cMidL[18];
                self.cMidL[18] = self.cMidL[17];
                self.cMidL[17] = self.cMidL[16];
                self.cMidL[16] = self.cMidL[15];
                self.cMidL[15] = self.cMidL[14];
                self.cMidL[14] = self.cMidL[13];
                self.cMidL[13] = self.cMidL[12];
                self.cMidL[12] = self.cMidL[11];
                self.cMidL[11] = self.cMidL[10];
                self.cMidL[10] = self.cMidL[9];
                self.cMidL[9] = self.cMidL[8];
                self.cMidL[8] = self.cMidL[7];
                self.cMidL[7] = self.cMidL[6];
                self.cMidL[6] = self.cMidL[5];
                self.cMidL[5] = self.cMidL[4];
                self.cMidL[4] = self.cMidL[3];
                self.cMidL[3] = self.cMidL[2];
                self.cMidL[2] = self.cMidL[1];
                self.cMidL[1] = self.cMidL[0];
                self.cMidL[0] = {
                    let __t = (inputSampleL - self.cMidPrevL);
                    accumulatorSampleL = __t;
                    __t
                };
                accumulatorSampleL *= self.fMid[0];
                accumulatorSampleL += (self.cMidL[1] * self.fMid[1]);
                accumulatorSampleL += (self.cMidL[2] * self.fMid[2]);
                accumulatorSampleL += (self.cMidL[3] * self.fMid[3]);
                accumulatorSampleL += (self.cMidL[4] * self.fMid[4]);
                accumulatorSampleL += (self.cMidL[5] * self.fMid[5]);
                accumulatorSampleL += (self.cMidL[6] * self.fMid[6]);
                accumulatorSampleL += (self.cMidL[7] * self.fMid[7]);
                accumulatorSampleL += (self.cMidL[8] * self.fMid[8]);
                accumulatorSampleL += (self.cMidL[9] * self.fMid[9]);
                accumulatorSampleL += (self.cMidL[10] * self.fMid[10]);
                accumulatorSampleL += (self.cMidL[11] * self.fMid[11]);
                accumulatorSampleL += (self.cMidL[12] * self.fMid[12]);
                accumulatorSampleL += (self.cMidL[13] * self.fMid[13]);
                accumulatorSampleL += (self.cMidL[14] * self.fMid[14]);
                accumulatorSampleL += (self.cMidL[15] * self.fMid[15]);
                accumulatorSampleL += (self.cMidL[16] * self.fMid[16]);
                accumulatorSampleL += (self.cMidL[17] * self.fMid[17]);
                accumulatorSampleL += (self.cMidL[18] * self.fMid[18]);
                accumulatorSampleL += (self.cMidL[19] * self.fMid[19]);
                correctionL = ((inputSampleL - self.cMidPrevL) - accumulatorSampleL);
                self.cMidPrevL = inputSampleL;
                inputSampleL -= correctionL;
                inputSampleL = ((inputSampleL * cWet) + (drySampleL * cDry));
                drySampleL = inputSampleL;
                self.cMidR[19] = self.cMidR[18];
                self.cMidR[18] = self.cMidR[17];
                self.cMidR[17] = self.cMidR[16];
                self.cMidR[16] = self.cMidR[15];
                self.cMidR[15] = self.cMidR[14];
                self.cMidR[14] = self.cMidR[13];
                self.cMidR[13] = self.cMidR[12];
                self.cMidR[12] = self.cMidR[11];
                self.cMidR[11] = self.cMidR[10];
                self.cMidR[10] = self.cMidR[9];
                self.cMidR[9] = self.cMidR[8];
                self.cMidR[8] = self.cMidR[7];
                self.cMidR[7] = self.cMidR[6];
                self.cMidR[6] = self.cMidR[5];
                self.cMidR[5] = self.cMidR[4];
                self.cMidR[4] = self.cMidR[3];
                self.cMidR[3] = self.cMidR[2];
                self.cMidR[2] = self.cMidR[1];
                self.cMidR[1] = self.cMidR[0];
                self.cMidR[0] = {
                    let __t = (inputSampleR - self.cMidPrevR);
                    accumulatorSampleR = __t;
                    __t
                };
                accumulatorSampleR *= self.fMid[0];
                accumulatorSampleR += (self.cMidR[1] * self.fMid[1]);
                accumulatorSampleR += (self.cMidR[2] * self.fMid[2]);
                accumulatorSampleR += (self.cMidR[3] * self.fMid[3]);
                accumulatorSampleR += (self.cMidR[4] * self.fMid[4]);
                accumulatorSampleR += (self.cMidR[5] * self.fMid[5]);
                accumulatorSampleR += (self.cMidR[6] * self.fMid[6]);
                accumulatorSampleR += (self.cMidR[7] * self.fMid[7]);
                accumulatorSampleR += (self.cMidR[8] * self.fMid[8]);
                accumulatorSampleR += (self.cMidR[9] * self.fMid[9]);
                accumulatorSampleR += (self.cMidR[10] * self.fMid[10]);
                accumulatorSampleR += (self.cMidR[11] * self.fMid[11]);
                accumulatorSampleR += (self.cMidR[12] * self.fMid[12]);
                accumulatorSampleR += (self.cMidR[13] * self.fMid[13]);
                accumulatorSampleR += (self.cMidR[14] * self.fMid[14]);
                accumulatorSampleR += (self.cMidR[15] * self.fMid[15]);
                accumulatorSampleR += (self.cMidR[16] * self.fMid[16]);
                accumulatorSampleR += (self.cMidR[17] * self.fMid[17]);
                accumulatorSampleR += (self.cMidR[18] * self.fMid[18]);
                accumulatorSampleR += (self.cMidR[19] * self.fMid[19]);
                correctionR = ((inputSampleR - self.cMidPrevR) - accumulatorSampleR);
                self.cMidPrevR = inputSampleR;
                inputSampleR -= correctionR;
                inputSampleR = ((inputSampleR * cWet) + (drySampleR * cDry));
                drySampleR = inputSampleR;
            }
            if (dWet > 0_f64) {
                self.dMidL[19] = self.dMidL[18];
                self.dMidL[18] = self.dMidL[17];
                self.dMidL[17] = self.dMidL[16];
                self.dMidL[16] = self.dMidL[15];
                self.dMidL[15] = self.dMidL[14];
                self.dMidL[14] = self.dMidL[13];
                self.dMidL[13] = self.dMidL[12];
                self.dMidL[12] = self.dMidL[11];
                self.dMidL[11] = self.dMidL[10];
                self.dMidL[10] = self.dMidL[9];
                self.dMidL[9] = self.dMidL[8];
                self.dMidL[8] = self.dMidL[7];
                self.dMidL[7] = self.dMidL[6];
                self.dMidL[6] = self.dMidL[5];
                self.dMidL[5] = self.dMidL[4];
                self.dMidL[4] = self.dMidL[3];
                self.dMidL[3] = self.dMidL[2];
                self.dMidL[2] = self.dMidL[1];
                self.dMidL[1] = self.dMidL[0];
                self.dMidL[0] = {
                    let __t = (inputSampleL - self.dMidPrevL);
                    accumulatorSampleL = __t;
                    __t
                };
                accumulatorSampleL *= self.fMid[0];
                accumulatorSampleL += (self.dMidL[1] * self.fMid[1]);
                accumulatorSampleL += (self.dMidL[2] * self.fMid[2]);
                accumulatorSampleL += (self.dMidL[3] * self.fMid[3]);
                accumulatorSampleL += (self.dMidL[4] * self.fMid[4]);
                accumulatorSampleL += (self.dMidL[5] * self.fMid[5]);
                accumulatorSampleL += (self.dMidL[6] * self.fMid[6]);
                accumulatorSampleL += (self.dMidL[7] * self.fMid[7]);
                accumulatorSampleL += (self.dMidL[8] * self.fMid[8]);
                accumulatorSampleL += (self.dMidL[9] * self.fMid[9]);
                accumulatorSampleL += (self.dMidL[10] * self.fMid[10]);
                accumulatorSampleL += (self.dMidL[11] * self.fMid[11]);
                accumulatorSampleL += (self.dMidL[12] * self.fMid[12]);
                accumulatorSampleL += (self.dMidL[13] * self.fMid[13]);
                accumulatorSampleL += (self.dMidL[14] * self.fMid[14]);
                accumulatorSampleL += (self.dMidL[15] * self.fMid[15]);
                accumulatorSampleL += (self.dMidL[16] * self.fMid[16]);
                accumulatorSampleL += (self.dMidL[17] * self.fMid[17]);
                accumulatorSampleL += (self.dMidL[18] * self.fMid[18]);
                accumulatorSampleL += (self.dMidL[19] * self.fMid[19]);
                correctionL = ((inputSampleL - self.dMidPrevL) - accumulatorSampleL);
                self.dMidPrevL = inputSampleL;
                inputSampleL -= correctionL;
                inputSampleL = ((inputSampleL * dWet) + (drySampleL * dDry));
                drySampleL = inputSampleL;
                self.dMidR[19] = self.dMidR[18];
                self.dMidR[18] = self.dMidR[17];
                self.dMidR[17] = self.dMidR[16];
                self.dMidR[16] = self.dMidR[15];
                self.dMidR[15] = self.dMidR[14];
                self.dMidR[14] = self.dMidR[13];
                self.dMidR[13] = self.dMidR[12];
                self.dMidR[12] = self.dMidR[11];
                self.dMidR[11] = self.dMidR[10];
                self.dMidR[10] = self.dMidR[9];
                self.dMidR[9] = self.dMidR[8];
                self.dMidR[8] = self.dMidR[7];
                self.dMidR[7] = self.dMidR[6];
                self.dMidR[6] = self.dMidR[5];
                self.dMidR[5] = self.dMidR[4];
                self.dMidR[4] = self.dMidR[3];
                self.dMidR[3] = self.dMidR[2];
                self.dMidR[2] = self.dMidR[1];
                self.dMidR[1] = self.dMidR[0];
                self.dMidR[0] = {
                    let __t = (inputSampleR - self.dMidPrevR);
                    accumulatorSampleR = __t;
                    __t
                };
                accumulatorSampleR *= self.fMid[0];
                accumulatorSampleR += (self.dMidR[1] * self.fMid[1]);
                accumulatorSampleR += (self.dMidR[2] * self.fMid[2]);
                accumulatorSampleR += (self.dMidR[3] * self.fMid[3]);
                accumulatorSampleR += (self.dMidR[4] * self.fMid[4]);
                accumulatorSampleR += (self.dMidR[5] * self.fMid[5]);
                accumulatorSampleR += (self.dMidR[6] * self.fMid[6]);
                accumulatorSampleR += (self.dMidR[7] * self.fMid[7]);
                accumulatorSampleR += (self.dMidR[8] * self.fMid[8]);
                accumulatorSampleR += (self.dMidR[9] * self.fMid[9]);
                accumulatorSampleR += (self.dMidR[10] * self.fMid[10]);
                accumulatorSampleR += (self.dMidR[11] * self.fMid[11]);
                accumulatorSampleR += (self.dMidR[12] * self.fMid[12]);
                accumulatorSampleR += (self.dMidR[13] * self.fMid[13]);
                accumulatorSampleR += (self.dMidR[14] * self.fMid[14]);
                accumulatorSampleR += (self.dMidR[15] * self.fMid[15]);
                accumulatorSampleR += (self.dMidR[16] * self.fMid[16]);
                accumulatorSampleR += (self.dMidR[17] * self.fMid[17]);
                accumulatorSampleR += (self.dMidR[18] * self.fMid[18]);
                accumulatorSampleR += (self.dMidR[19] * self.fMid[19]);
                correctionR = ((inputSampleR - self.dMidPrevR) - accumulatorSampleR);
                self.dMidPrevR = inputSampleR;
                inputSampleR -= correctionR;
                inputSampleR = ((inputSampleR * dWet) + (drySampleR * dDry));
                drySampleR = inputSampleR;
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
