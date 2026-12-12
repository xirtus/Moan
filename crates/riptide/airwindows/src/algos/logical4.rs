// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Logical4: port of `libs/airwindows/src/{Logical4.h, Logical4.cpp, Logical4Proc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 5;

pub struct Logical4 {
    pub base: AwBase,
    controlAposL: f64,
    controlAnegL: f64,
    controlBposL: f64,
    controlBnegL: f64,
    targetposL: f64,
    targetnegL: f64,
    controlAposBL: f64,
    controlAnegBL: f64,
    controlBposBL: f64,
    controlBnegBL: f64,
    targetposBL: f64,
    targetnegBL: f64,
    controlAposCL: f64,
    controlAnegCL: f64,
    controlBposCL: f64,
    controlBnegCL: f64,
    targetposCL: f64,
    targetnegCL: f64,
    avgAL: f64,
    avgBL: f64,
    avgCL: f64,
    avgDL: f64,
    avgEL: f64,
    avgFL: f64,
    nvgAL: f64,
    nvgBL: f64,
    nvgCL: f64,
    nvgDL: f64,
    nvgEL: f64,
    nvgFL: f64,
    dL: Vec<f64>,
    controlL: f64,
    bL: Vec<f64>,
    controlBL: f64,
    cL: Vec<f64>,
    controlCL: f64,
    controlAposR: f64,
    controlAnegR: f64,
    controlBposR: f64,
    controlBnegR: f64,
    targetposR: f64,
    targetnegR: f64,
    controlAposBR: f64,
    controlAnegBR: f64,
    controlBposBR: f64,
    controlBnegBR: f64,
    targetposBR: f64,
    targetnegBR: f64,
    controlAposCR: f64,
    controlAnegCR: f64,
    controlBposCR: f64,
    controlBnegCR: f64,
    targetposCR: f64,
    targetnegCR: f64,
    avgAR: f64,
    avgBR: f64,
    avgCR: f64,
    avgDR: f64,
    avgER: f64,
    avgFR: f64,
    nvgAR: f64,
    nvgBR: f64,
    nvgCR: f64,
    nvgDR: f64,
    nvgER: f64,
    nvgFR: f64,
    dR: Vec<f64>,
    controlR: f64,
    bR: Vec<f64>,
    controlBR: f64,
    cR: Vec<f64>,
    controlCR: f64,
    gcount: i32,
    fpNShapeL: f64,
    fpNShapeR: f64,
    fpFlip: bool,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl Logical4 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Logical4 {
            base: AwBase::new(5),
            controlAposL: 0.0,
            controlAnegL: 0.0,
            controlBposL: 0.0,
            controlBnegL: 0.0,
            targetposL: 0.0,
            targetnegL: 0.0,
            controlAposBL: 0.0,
            controlAnegBL: 0.0,
            controlBposBL: 0.0,
            controlBnegBL: 0.0,
            targetposBL: 0.0,
            targetnegBL: 0.0,
            controlAposCL: 0.0,
            controlAnegCL: 0.0,
            controlBposCL: 0.0,
            controlBnegCL: 0.0,
            targetposCL: 0.0,
            targetnegCL: 0.0,
            avgAL: 0.0,
            avgBL: 0.0,
            avgCL: 0.0,
            avgDL: 0.0,
            avgEL: 0.0,
            avgFL: 0.0,
            nvgAL: 0.0,
            nvgBL: 0.0,
            nvgCL: 0.0,
            nvgDL: 0.0,
            nvgEL: 0.0,
            nvgFL: 0.0,
            dL: vec![0.0; 1000],
            controlL: 0.0,
            bL: vec![0.0; 1000],
            controlBL: 0.0,
            cL: vec![0.0; 1000],
            controlCL: 0.0,
            controlAposR: 0.0,
            controlAnegR: 0.0,
            controlBposR: 0.0,
            controlBnegR: 0.0,
            targetposR: 0.0,
            targetnegR: 0.0,
            controlAposBR: 0.0,
            controlAnegBR: 0.0,
            controlBposBR: 0.0,
            controlBnegBR: 0.0,
            targetposBR: 0.0,
            targetnegBR: 0.0,
            controlAposCR: 0.0,
            controlAnegCR: 0.0,
            controlBposCR: 0.0,
            controlBnegCR: 0.0,
            targetposCR: 0.0,
            targetnegCR: 0.0,
            avgAR: 0.0,
            avgBR: 0.0,
            avgCR: 0.0,
            avgDR: 0.0,
            avgER: 0.0,
            avgFR: 0.0,
            nvgAR: 0.0,
            nvgBR: 0.0,
            nvgCR: 0.0,
            nvgDR: 0.0,
            nvgER: 0.0,
            nvgFR: 0.0,
            dR: vec![0.0; 1000],
            controlR: 0.0,
            bR: vec![0.0; 1000],
            controlBR: 0.0,
            cR: vec![0.0; 1000],
            controlCR: 0.0,
            gcount: 0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            fpFlip: false,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0.20000000000000001_f64) as f32);
        self.C = ((0.19202020202020201_f64) as f32);
        self.D = ((0.5_f64) as f32);
        self.E = ((1_f64) as f32);
        self.controlAposL = 1_f64;
        self.controlAnegL = 1_f64;
        self.controlBposL = 1_f64;
        self.controlBnegL = 1_f64;
        self.targetposL = 1_f64;
        self.targetnegL = 1_f64;
        self.controlAposBL = 1_f64;
        self.controlAnegBL = 1_f64;
        self.controlBposBL = 1_f64;
        self.controlBnegBL = 1_f64;
        self.targetposBL = 1_f64;
        self.targetnegBL = 1_f64;
        self.controlAposCL = 1_f64;
        self.controlAnegCL = 1_f64;
        self.controlBposCL = 1_f64;
        self.controlBnegCL = 1_f64;
        self.targetposCL = 1_f64;
        self.targetnegCL = 1_f64;
        self.avgAL = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.avgFL = __t;
                            __t
                        };
                        self.avgEL = __t;
                        __t
                    };
                    self.avgDL = __t;
                    __t
                };
                self.avgCL = __t;
                __t
            };
            self.avgBL = __t;
            __t
        };
        self.nvgAL = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.nvgFL = __t;
                            __t
                        };
                        self.nvgEL = __t;
                        __t
                    };
                    self.nvgDL = __t;
                    __t
                };
                self.nvgCL = __t;
                __t
            };
            self.nvgBL = __t;
            __t
        };
        self.controlAposR = 1_f64;
        self.controlAnegR = 1_f64;
        self.controlBposR = 1_f64;
        self.controlBnegR = 1_f64;
        self.targetposR = 1_f64;
        self.targetnegR = 1_f64;
        self.controlAposBR = 1_f64;
        self.controlAnegBR = 1_f64;
        self.controlBposBR = 1_f64;
        self.controlBnegBR = 1_f64;
        self.targetposBR = 1_f64;
        self.targetnegBR = 1_f64;
        self.controlAposCR = 1_f64;
        self.controlAnegCR = 1_f64;
        self.controlBposCR = 1_f64;
        self.controlBnegCR = 1_f64;
        self.targetposCR = 1_f64;
        self.targetnegCR = 1_f64;
        self.avgAR = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.avgFR = __t;
                            __t
                        };
                        self.avgER = __t;
                        __t
                    };
                    self.avgDR = __t;
                    __t
                };
                self.avgCR = __t;
                __t
            };
            self.avgBR = __t;
            __t
        };
        self.nvgAR = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.nvgFR = __t;
                            __t
                        };
                        self.nvgER = __t;
                        __t
                    };
                    self.nvgDR = __t;
                    __t
                };
                self.nvgCR = __t;
                __t
            };
            self.nvgBR = __t;
            __t
        };
        {
            let mut count: i32 = 0;
            while (count < 999) {
                self.dL[(count) as usize] = ((0) as f64);
                self.bL[(count) as usize] = ((0) as f64);
                self.cL[(count) as usize] = ((0) as f64);
                self.dR[(count) as usize] = ((0) as f64);
                self.bR[(count) as usize] = ((0) as f64);
                self.cR[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        self.controlL = ((0) as f64);
        self.controlBL = ((0) as f64);
        self.controlCL = ((0) as f64);
        self.controlR = ((0) as f64);
        self.controlBR = ((0) as f64);
        self.controlCR = ((0) as f64);
        self.gcount = 0;
        self.fpFlip = true;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Logical4 {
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
                4 => {
                    self.E = value;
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
                4 => {
                    return self.E;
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
                    vst_strncpy(text, "Threshold");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Ratio");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Attack");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Makeup Gain");
                    break 'sw1;
                }
                4 => {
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
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2 | 3 | 4);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                self.base.float2string(
                    (((((if isExternal { extVal } else { self.A }) as f64) * 40_f64) - 20_f64)
                        as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                {
                    let mut val: f32 = (if isExternal { extVal } else { self.B });
                    self.base
                        .float2string((((((val * val) as f64) * 15_f64) + 1_f64) as f32), text);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                {
                    let mut val: f32 = (if isExternal { extVal } else { self.C });
                    self.base
                        .float2string((((((val * val) as f64) * 99_f64) + 1_f64) as f32), text);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 3) {
                __ft = true;
                self.base.float2string(
                    (((((if isExternal { extVal } else { self.D }) as f64) * 40_f64) - 20_f64)
                        as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 4) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.E }) as f64) * 100_f64) as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || !__any {
                __ft = true;
                break 'sw1;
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
                0 => {
                    (*f) = (((v + ((20) as f64)) / 40_f64) as f32);
                    break 'sw1;
                }
                1 => {
                    (*f) = ((if (v < ((0) as f64)) {
                        ((0) as f64)
                    } else {
                        sqrt(((v - ((1) as f64)) / 15_f64))
                    }) as f32);
                    break 'sw1;
                }
                2 => {
                    (*f) = ((if (v < ((0) as f64)) {
                        ((0) as f64)
                    } else {
                        sqrt(((v - ((1) as f64)) / 99_f64))
                    }) as f32);
                    break 'sw1;
                }
                3 => {
                    (*f) = (((v + ((20) as f64)) / 40_f64) as f32);
                    break 'sw1;
                }
                4 => {
                    (*f) = ((v / 100_f64) as f32);
                    break 'sw1;
                }
                _ => {}
            }
        }
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return ((index == 0) || (index == 3));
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
                    vst_strncpy(text, ": 1");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "ms");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "%");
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
        let mut drySampleL: f32 = 0.0;
        let mut drySampleR: f32 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut inputpos: f64 = 0.0;
        let mut inputneg: f64 = 0.0;
        let mut calcpos: f64 = 0.0;
        let mut calcneg: f64 = 0.0;
        let mut outputpos: f64 = 0.0;
        let mut outputneg: f64 = 0.0;
        let mut totalmultiplier: f64 = 0.0;
        let mut inputgain: f64 = pow(
            10_f64,
            ((-((((self.A) as f64) * 40_f64) - 20_f64)) / 20_f64),
        );
        let mut compoutgain: f64 = inputgain;
        let mut attackspeed: f64 = ((((self.C * self.C) as f64) * 99_f64) + 1_f64);
        attackspeed = (10_f64 / sqrt(attackspeed));
        let mut divisor: f64 = (7.8200000000000003E-4_f64 * attackspeed);
        divisor /= overallscale;
        let mut remainder: f64 = divisor;
        divisor = (1_f64 - divisor);
        let mut divisorB: f64 = (8.1899999999999995E-4_f64 * attackspeed);
        divisorB /= overallscale;
        let mut remainderB: f64 = divisorB;
        divisorB = (1_f64 - divisorB);
        let mut divisorC: f64 = 8.5700000000000001E-4_f64;
        divisorC /= overallscale;
        let mut remainderC: f64 = (divisorC * attackspeed);
        divisorC = (1_f64 - divisorC);
        let mut dynamicDivisor: f64 = 0.0;
        let mut dynamicRemainder: f64 = 0.0;
        let mut intensity: f64 = 0.044555600000000001_f64;
        let mut depthA: f64 = 2.4199999999999999_f64;
        let mut offsetA: i32 = ((depthA * overallscale) as i32);
        if (offsetA < 1) {
            offsetA = 1;
        }
        if (offsetA > 498) {
            offsetA = 498;
        }
        let mut depthB: f64 = 2.4199999999999999_f64;
        let mut offsetB: i32 = ((depthB * overallscale) as i32);
        if (offsetB < 1) {
            offsetB = 1;
        }
        if (offsetB > 498) {
            offsetB = 498;
        }
        let mut depthC: f64 = 2.4199999999999999_f64;
        let mut offsetC: i32 = ((depthC * overallscale) as i32);
        if (offsetC < 1) {
            offsetC = 1;
        }
        if (offsetC > 498) {
            offsetC = 498;
        }
        let mut clamp: f64 = 0.0;
        let mut thickness: f64 = 0.0;
        let mut out: f64 = 0.0;
        let mut bridgerectifier: f64 = 0.0;
        let mut powerSag: f64 = 0.0033002236853241027_f64;
        let mut ratio: f64 = (sqrt(((((self.B * self.B) as f64) * 15_f64) + 1_f64)) - 1_f64);
        if (ratio > 2.9999899999999999_f64) {
            ratio = 2.9999899999999999_f64;
        }
        if (ratio < 0_f64) {
            ratio = 0_f64;
        }
        let mut ratioselector: i32 = ((floor(ratio)) as i32);
        ratio -= ((ratioselector) as f64);
        let mut invRatio: f64 = (1_f64 - ratio);
        let mut outSampleAL: f64 = 0_f64;
        let mut outSampleBL: f64 = 0_f64;
        let mut outSampleCL: f64 = 0_f64;
        let mut outSampleAR: f64 = 0_f64;
        let mut outSampleBR: f64 = 0_f64;
        let mut outSampleCR: f64 = 0_f64;
        let mut outputgain: f64 = pow(10_f64, (((((self.D) as f64) * 40_f64) - 20_f64) / 20_f64));
        let mut wet: f64 = ((self.E) as f64);
        let mut dry: f64 = (1_f64 - wet);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = ((inputSampleL) as f32);
            drySampleR = ((inputSampleR) as f32);
            self.gcount = self.gcount.wrapping_sub(1);
            if ((self.gcount < 0) || (self.gcount > 499)) {
                self.gcount = 499;
            }
            self.dL[((self.gcount).wrapping_add(499)) as usize] = {
                let __t = (fabs(inputSampleL)
                    * (intensity
                        - ((((self.controlAposL + self.controlBposL) + self.controlAnegL)
                            + self.controlBnegL)
                            * powerSag)));
                self.dL[(self.gcount) as usize] = __t;
                __t
            };
            self.controlL += (self.dL[(self.gcount) as usize] / ((offsetA) as f64));
            self.controlL -=
                (self.dL[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
            self.controlL -= 9.9999999999999995E-7_f64;
            clamp = ((1) as f64);
            if (self.controlL < ((0) as f64)) {
                self.controlL = ((0) as f64);
            }
            if (self.controlL > ((1) as f64)) {
                clamp -= (self.controlL - ((1) as f64));
                self.controlL = ((1) as f64);
            }
            if (clamp < 0.5_f64) {
                clamp = 0.5_f64;
            }
            thickness = (((1_f64 - self.controlL) * 2_f64) - 1_f64);
            out = fabs(thickness);
            bridgerectifier = fabs(inputSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            if (thickness > ((0) as f64)) {
                bridgerectifier = sin(bridgerectifier);
            } else {
                bridgerectifier = (((1) as f64) - cos(bridgerectifier));
            }
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = ((inputSampleL * (((1) as f64) - out)) + (bridgerectifier * out));
            } else {
                inputSampleL = ((inputSampleL * (((1) as f64) - out)) - (bridgerectifier * out));
            }
            if (clamp != 1_f64) {
                inputSampleL *= clamp;
            }
            self.dR[((self.gcount).wrapping_add(499)) as usize] = {
                let __t = (fabs(inputSampleR)
                    * (intensity
                        - ((((self.controlAposR + self.controlBposR) + self.controlAnegR)
                            + self.controlBnegR)
                            * powerSag)));
                self.dR[(self.gcount) as usize] = __t;
                __t
            };
            self.controlR += (self.dR[(self.gcount) as usize] / ((offsetA) as f64));
            self.controlR -=
                (self.dR[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
            self.controlR -= 9.9999999999999995E-7_f64;
            clamp = ((1) as f64);
            if (self.controlR < ((0) as f64)) {
                self.controlR = ((0) as f64);
            }
            if (self.controlR > ((1) as f64)) {
                clamp -= (self.controlR - ((1) as f64));
                self.controlR = ((1) as f64);
            }
            if (clamp < 0.5_f64) {
                clamp = 0.5_f64;
            }
            thickness = (((1_f64 - self.controlR) * 2_f64) - 1_f64);
            out = fabs(thickness);
            bridgerectifier = fabs(inputSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            if (thickness > ((0) as f64)) {
                bridgerectifier = sin(bridgerectifier);
            } else {
                bridgerectifier = (((1) as f64) - cos(bridgerectifier));
            }
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = ((inputSampleR * (((1) as f64) - out)) + (bridgerectifier * out));
            } else {
                inputSampleR = ((inputSampleR * (((1) as f64) - out)) - (bridgerectifier * out));
            }
            if (clamp != 1_f64) {
                inputSampleR *= clamp;
            }
            if (inputgain != 1_f64) {
                inputSampleL *= inputgain;
            }
            inputpos = (((inputSampleL * fpOld) + (self.avgAL * fpNew)) + 1_f64);
            self.avgAL = inputSampleL;
            if (inputpos < 0.001_f64) {
                inputpos = 0.001_f64;
            }
            outputpos = (inputpos / 2_f64);
            if (outputpos > 1_f64) {
                outputpos = 1_f64;
            }
            inputpos *= inputpos;
            dynamicRemainder = (remainder * (inputpos + 1_f64));
            if (dynamicRemainder > 1_f64) {
                dynamicRemainder = 1_f64;
            }
            dynamicDivisor = (1_f64 - dynamicRemainder);
            self.targetposL *= dynamicDivisor;
            self.targetposL += (inputpos * dynamicRemainder);
            calcpos = pow((1_f64 / self.targetposL), ((2) as f64));
            inputneg = ((((-inputSampleL) * fpOld) + (self.nvgAL * fpNew)) + 1_f64);
            self.nvgAL = (-inputSampleL);
            if (inputneg < 0.001_f64) {
                inputneg = 0.001_f64;
            }
            outputneg = (inputneg / 2_f64);
            if (outputneg > 1_f64) {
                outputneg = 1_f64;
            }
            inputneg *= inputneg;
            dynamicRemainder = (remainder * (inputneg + 1_f64));
            if (dynamicRemainder > 1_f64) {
                dynamicRemainder = 1_f64;
            }
            dynamicDivisor = (1_f64 - dynamicRemainder);
            self.targetnegL *= dynamicDivisor;
            self.targetnegL += (inputneg * dynamicRemainder);
            calcneg = pow((1_f64 / self.targetnegL), ((2) as f64));
            if (inputSampleL > ((0) as f64)) {
                if (((true) as i32) == ((self.fpFlip) as i32)) {
                    self.controlAposL *= divisor;
                    self.controlAposL += (calcpos * remainder);
                    if (self.controlAposR > self.controlAposL) {
                        self.controlAposR = ((self.controlAposR + self.controlAposL) * 0.5_f64);
                    }
                } else {
                    self.controlBposL *= divisor;
                    self.controlBposL += (calcpos * remainder);
                    if (self.controlBposR > self.controlBposL) {
                        self.controlBposR = ((self.controlBposR + self.controlBposL) * 0.5_f64);
                    }
                }
            } else {
                if (((true) as i32) == ((self.fpFlip) as i32)) {
                    self.controlAnegL *= divisor;
                    self.controlAnegL += (calcneg * remainder);
                    if (self.controlAnegR > self.controlAnegL) {
                        self.controlAnegR = ((self.controlAnegR + self.controlAnegL) * 0.5_f64);
                    }
                } else {
                    self.controlBnegL *= divisor;
                    self.controlBnegL += (calcneg * remainder);
                    if (self.controlBnegR > self.controlBnegL) {
                        self.controlBnegR = ((self.controlBnegR + self.controlBnegL) * 0.5_f64);
                    }
                }
            }
            if (((true) as i32) == ((self.fpFlip) as i32)) {
                totalmultiplier =
                    ((self.controlAposL * outputpos) + (self.controlAnegL * outputneg));
            } else {
                totalmultiplier =
                    ((self.controlBposL * outputpos) + (self.controlBnegL * outputneg));
            }
            if (totalmultiplier != 1_f64) {
                inputSampleL *= totalmultiplier;
            }
            if (inputSampleL > 36_f64) {
                inputSampleL = 36_f64;
            }
            if (inputSampleL < (-36_f64)) {
                inputSampleL = (-36_f64);
            }
            outSampleAL = (inputSampleL / compoutgain);
            if (inputgain != 1_f64) {
                inputSampleR *= inputgain;
            }
            inputpos = (((inputSampleR * fpOld) + (self.avgAR * fpNew)) + 1_f64);
            self.avgAR = inputSampleR;
            if (inputpos < 0.001_f64) {
                inputpos = 0.001_f64;
            }
            outputpos = (inputpos / 2_f64);
            if (outputpos > 1_f64) {
                outputpos = 1_f64;
            }
            inputpos *= inputpos;
            dynamicRemainder = (remainder * (inputpos + 1_f64));
            if (dynamicRemainder > 1_f64) {
                dynamicRemainder = 1_f64;
            }
            dynamicDivisor = (1_f64 - dynamicRemainder);
            self.targetposR *= dynamicDivisor;
            self.targetposR += (inputpos * dynamicRemainder);
            calcpos = pow((1_f64 / self.targetposR), ((2) as f64));
            inputneg = ((((-inputSampleR) * fpOld) + (self.nvgAR * fpNew)) + 1_f64);
            self.nvgAR = (-inputSampleR);
            if (inputneg < 0.001_f64) {
                inputneg = 0.001_f64;
            }
            outputneg = (inputneg / 2_f64);
            if (outputneg > 1_f64) {
                outputneg = 1_f64;
            }
            inputneg *= inputneg;
            dynamicRemainder = (remainder * (inputneg + 1_f64));
            if (dynamicRemainder > 1_f64) {
                dynamicRemainder = 1_f64;
            }
            dynamicDivisor = (1_f64 - dynamicRemainder);
            self.targetnegR *= dynamicDivisor;
            self.targetnegR += (inputneg * dynamicRemainder);
            calcneg = pow((1_f64 / self.targetnegR), ((2) as f64));
            if (inputSampleR > ((0) as f64)) {
                if (((true) as i32) == ((self.fpFlip) as i32)) {
                    self.controlAposR *= divisor;
                    self.controlAposR += (calcpos * remainder);
                    if (self.controlAposL > self.controlAposR) {
                        self.controlAposL = ((self.controlAposR + self.controlAposL) * 0.5_f64);
                    }
                } else {
                    self.controlBposR *= divisor;
                    self.controlBposR += (calcpos * remainder);
                    if (self.controlBposL > self.controlBposR) {
                        self.controlBposL = ((self.controlBposR + self.controlBposL) * 0.5_f64);
                    }
                }
            } else {
                if (((true) as i32) == ((self.fpFlip) as i32)) {
                    self.controlAnegR *= divisor;
                    self.controlAnegR += (calcneg * remainder);
                    if (self.controlAnegL > self.controlAnegR) {
                        self.controlAnegL = ((self.controlAnegR + self.controlAnegL) * 0.5_f64);
                    }
                } else {
                    self.controlBnegR *= divisor;
                    self.controlBnegR += (calcneg * remainder);
                    if (self.controlBnegL > self.controlBnegR) {
                        self.controlBnegL = ((self.controlBnegR + self.controlBnegL) * 0.5_f64);
                    }
                }
            }
            if (((true) as i32) == ((self.fpFlip) as i32)) {
                totalmultiplier =
                    ((self.controlAposR * outputpos) + (self.controlAnegR * outputneg));
            } else {
                totalmultiplier =
                    ((self.controlBposR * outputpos) + (self.controlBnegR * outputneg));
            }
            if (totalmultiplier != 1_f64) {
                inputSampleR *= totalmultiplier;
            }
            if (inputSampleR > 36_f64) {
                inputSampleR = 36_f64;
            }
            if (inputSampleR < (-36_f64)) {
                inputSampleR = (-36_f64);
            }
            outSampleAR = (inputSampleR / compoutgain);
            if (ratioselector > 0) {
                self.bL[((self.gcount).wrapping_add(499)) as usize] = {
                    let __t = (fabs(inputSampleL)
                        * (intensity
                            - ((((self.controlAposBL + self.controlBposBL)
                                + self.controlAnegBL)
                                + self.controlBnegBL)
                                * powerSag)));
                    self.bL[(self.gcount) as usize] = __t;
                    __t
                };
                self.controlBL += (self.bL[(self.gcount) as usize] / ((offsetB) as f64));
                self.controlBL -=
                    (self.bL[((self.gcount).wrapping_add(offsetB)) as usize] / ((offsetB) as f64));
                self.controlBL -= 9.9999999999999995E-7_f64;
                clamp = ((1) as f64);
                if (self.controlBL < ((0) as f64)) {
                    self.controlBL = ((0) as f64);
                }
                if (self.controlBL > ((1) as f64)) {
                    clamp -= (self.controlBL - ((1) as f64));
                    self.controlBL = ((1) as f64);
                }
                if (clamp < 0.5_f64) {
                    clamp = 0.5_f64;
                }
                thickness = (((1_f64 - self.controlBL) * 2_f64) - 1_f64);
                out = fabs(thickness);
                bridgerectifier = fabs(inputSampleL);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                if (thickness > ((0) as f64)) {
                    bridgerectifier = sin(bridgerectifier);
                } else {
                    bridgerectifier = (((1) as f64) - cos(bridgerectifier));
                }
                if (inputSampleL > ((0) as f64)) {
                    inputSampleL =
                        ((inputSampleL * (((1) as f64) - out)) + (bridgerectifier * out));
                } else {
                    inputSampleL =
                        ((inputSampleL * (((1) as f64) - out)) - (bridgerectifier * out));
                }
                if (clamp != 1_f64) {
                    inputSampleL *= clamp;
                }
                self.bR[((self.gcount).wrapping_add(499)) as usize] = {
                    let __t = (fabs(inputSampleR)
                        * (intensity
                            - ((((self.controlAposBR + self.controlBposBR)
                                + self.controlAnegBR)
                                + self.controlBnegBR)
                                * powerSag)));
                    self.bR[(self.gcount) as usize] = __t;
                    __t
                };
                self.controlBR += (self.bR[(self.gcount) as usize] / ((offsetB) as f64));
                self.controlBR -=
                    (self.bR[((self.gcount).wrapping_add(offsetB)) as usize] / ((offsetB) as f64));
                self.controlBR -= 9.9999999999999995E-7_f64;
                clamp = ((1) as f64);
                if (self.controlBR < ((0) as f64)) {
                    self.controlBR = ((0) as f64);
                }
                if (self.controlBR > ((1) as f64)) {
                    clamp -= (self.controlBR - ((1) as f64));
                    self.controlBR = ((1) as f64);
                }
                if (clamp < 0.5_f64) {
                    clamp = 0.5_f64;
                }
                thickness = (((1_f64 - self.controlBR) * 2_f64) - 1_f64);
                out = fabs(thickness);
                bridgerectifier = fabs(inputSampleR);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                if (thickness > ((0) as f64)) {
                    bridgerectifier = sin(bridgerectifier);
                } else {
                    bridgerectifier = (((1) as f64) - cos(bridgerectifier));
                }
                if (inputSampleR > ((0) as f64)) {
                    inputSampleR =
                        ((inputSampleR * (((1) as f64) - out)) + (bridgerectifier * out));
                } else {
                    inputSampleR =
                        ((inputSampleR * (((1) as f64) - out)) - (bridgerectifier * out));
                }
                if (clamp != 1_f64) {
                    inputSampleR *= clamp;
                }
                inputpos = (((inputSampleL * fpOld) + (self.avgBL * fpNew)) + 1_f64);
                self.avgBL = inputSampleL;
                if (inputpos < 0.001_f64) {
                    inputpos = 0.001_f64;
                }
                outputpos = (inputpos / 2_f64);
                if (outputpos > 1_f64) {
                    outputpos = 1_f64;
                }
                inputpos *= inputpos;
                dynamicRemainder = (remainderB * (inputpos + 1_f64));
                if (dynamicRemainder > 1_f64) {
                    dynamicRemainder = 1_f64;
                }
                dynamicDivisor = (1_f64 - dynamicRemainder);
                self.targetposBL *= dynamicDivisor;
                self.targetposBL += (inputpos * dynamicRemainder);
                calcpos = pow((1_f64 / self.targetposBL), ((2) as f64));
                inputneg = ((((-inputSampleL) * fpOld) + (self.nvgBL * fpNew)) + 1_f64);
                self.nvgBL = (-inputSampleL);
                if (inputneg < 0.001_f64) {
                    inputneg = 0.001_f64;
                }
                outputneg = (inputneg / 2_f64);
                if (outputneg > 1_f64) {
                    outputneg = 1_f64;
                }
                inputneg *= inputneg;
                dynamicRemainder = (remainderB * (inputneg + 1_f64));
                if (dynamicRemainder > 1_f64) {
                    dynamicRemainder = 1_f64;
                }
                dynamicDivisor = (1_f64 - dynamicRemainder);
                self.targetnegBL *= dynamicDivisor;
                self.targetnegBL += (inputneg * dynamicRemainder);
                calcneg = pow((1_f64 / self.targetnegBL), ((2) as f64));
                if (inputSampleL > ((0) as f64)) {
                    if (((true) as i32) == ((self.fpFlip) as i32)) {
                        self.controlAposBL *= divisorB;
                        self.controlAposBL += (calcpos * remainderB);
                        if (self.controlAposBR > self.controlAposBL) {
                            self.controlAposBR =
                                ((self.controlAposBR + self.controlAposBL) * 0.5_f64);
                        }
                    } else {
                        self.controlBposBL *= divisorB;
                        self.controlBposBL += (calcpos * remainderB);
                        if (self.controlBposBR > self.controlBposBL) {
                            self.controlBposBR =
                                ((self.controlBposBR + self.controlBposBL) * 0.5_f64);
                        }
                    }
                } else {
                    if (((true) as i32) == ((self.fpFlip) as i32)) {
                        self.controlAnegBL *= divisorB;
                        self.controlAnegBL += (calcneg * remainderB);
                        if (self.controlAnegBR > self.controlAnegBL) {
                            self.controlAnegBR =
                                ((self.controlAnegBR + self.controlAnegBL) * 0.5_f64);
                        }
                    } else {
                        self.controlBnegBL *= divisorB;
                        self.controlBnegBL += (calcneg * remainderB);
                        if (self.controlBnegBR > self.controlBnegBL) {
                            self.controlBnegBR =
                                ((self.controlBnegBR + self.controlBnegBL) * 0.5_f64);
                        }
                    }
                }
                if (((true) as i32) == ((self.fpFlip) as i32)) {
                    totalmultiplier =
                        ((self.controlAposBL * outputpos) + (self.controlAnegBL * outputneg));
                } else {
                    totalmultiplier =
                        ((self.controlBposBL * outputpos) + (self.controlBnegBL * outputneg));
                }
                if (totalmultiplier != 1_f64) {
                    inputSampleL *= totalmultiplier;
                }
                if (inputSampleL > 36_f64) {
                    inputSampleL = 36_f64;
                }
                if (inputSampleL < (-36_f64)) {
                    inputSampleL = (-36_f64);
                }
                outSampleBL = (inputSampleL / compoutgain);
                inputpos = (((inputSampleR * fpOld) + (self.avgBR * fpNew)) + 1_f64);
                self.avgBR = inputSampleR;
                if (inputpos < 0.001_f64) {
                    inputpos = 0.001_f64;
                }
                outputpos = (inputpos / 2_f64);
                if (outputpos > 1_f64) {
                    outputpos = 1_f64;
                }
                inputpos *= inputpos;
                dynamicRemainder = (remainderB * (inputpos + 1_f64));
                if (dynamicRemainder > 1_f64) {
                    dynamicRemainder = 1_f64;
                }
                dynamicDivisor = (1_f64 - dynamicRemainder);
                self.targetposBR *= dynamicDivisor;
                self.targetposBR += (inputpos * dynamicRemainder);
                calcpos = pow((1_f64 / self.targetposBR), ((2) as f64));
                inputneg = ((((-inputSampleR) * fpOld) + (self.nvgBR * fpNew)) + 1_f64);
                self.nvgBR = (-inputSampleR);
                if (inputneg < 0.001_f64) {
                    inputneg = 0.001_f64;
                }
                outputneg = (inputneg / 2_f64);
                if (outputneg > 1_f64) {
                    outputneg = 1_f64;
                }
                inputneg *= inputneg;
                dynamicRemainder = (remainderB * (inputneg + 1_f64));
                if (dynamicRemainder > 1_f64) {
                    dynamicRemainder = 1_f64;
                }
                dynamicDivisor = (1_f64 - dynamicRemainder);
                self.targetnegBR *= dynamicDivisor;
                self.targetnegBR += (inputneg * dynamicRemainder);
                calcneg = pow((1_f64 / self.targetnegBR), ((2) as f64));
                if (inputSampleR > ((0) as f64)) {
                    if (((true) as i32) == ((self.fpFlip) as i32)) {
                        self.controlAposBR *= divisorB;
                        self.controlAposBR += (calcpos * remainderB);
                        if (self.controlAposBL > self.controlAposBR) {
                            self.controlAposBL =
                                ((self.controlAposBR + self.controlAposBL) * 0.5_f64);
                        }
                    } else {
                        self.controlBposBR *= divisorB;
                        self.controlBposBR += (calcpos * remainderB);
                        if (self.controlBposBL > self.controlBposBR) {
                            self.controlBposBL =
                                ((self.controlBposBR + self.controlBposBL) * 0.5_f64);
                        }
                    }
                } else {
                    if (((true) as i32) == ((self.fpFlip) as i32)) {
                        self.controlAnegBR *= divisorB;
                        self.controlAnegBR += (calcneg * remainderB);
                        if (self.controlAnegBL > self.controlAnegBR) {
                            self.controlAnegBL =
                                ((self.controlAnegBR + self.controlAnegBL) * 0.5_f64);
                        }
                    } else {
                        self.controlBnegBR *= divisorB;
                        self.controlBnegBR += (calcneg * remainderB);
                        if (self.controlBnegBL > self.controlBnegBR) {
                            self.controlBnegBL =
                                ((self.controlBnegBR + self.controlBnegBL) * 0.5_f64);
                        }
                    }
                }
                if (((true) as i32) == ((self.fpFlip) as i32)) {
                    totalmultiplier =
                        ((self.controlAposBR * outputpos) + (self.controlAnegBR * outputneg));
                } else {
                    totalmultiplier =
                        ((self.controlBposBR * outputpos) + (self.controlBnegBR * outputneg));
                }
                if (totalmultiplier != 1_f64) {
                    inputSampleR *= totalmultiplier;
                }
                if (inputSampleR > 36_f64) {
                    inputSampleR = 36_f64;
                }
                if (inputSampleR < (-36_f64)) {
                    inputSampleR = (-36_f64);
                }
                outSampleBR = (inputSampleR / compoutgain);
                if (ratioselector > 1) {
                    self.cL[((self.gcount).wrapping_add(499)) as usize] = {
                        let __t = (fabs(inputSampleL)
                            * (intensity
                                - ((((self.controlAposCL + self.controlBposCL)
                                    + self.controlAnegCL)
                                    + self.controlBnegCL)
                                    * powerSag)));
                        self.cL[(self.gcount) as usize] = __t;
                        __t
                    };
                    self.controlCL += (self.cL[(self.gcount) as usize] / ((offsetC) as f64));
                    self.controlCL -= (self.cL[((self.gcount).wrapping_add(offsetB)) as usize]
                        / ((offsetC) as f64));
                    self.controlCL -= 9.9999999999999995E-7_f64;
                    clamp = ((1) as f64);
                    if (self.controlCL < ((0) as f64)) {
                        self.controlCL = ((0) as f64);
                    }
                    if (self.controlCL > ((1) as f64)) {
                        clamp -= (self.controlCL - ((1) as f64));
                        self.controlCL = ((1) as f64);
                    }
                    if (clamp < 0.5_f64) {
                        clamp = 0.5_f64;
                    }
                    thickness = (((1_f64 - self.controlCL) * 2_f64) - 1_f64);
                    out = fabs(thickness);
                    bridgerectifier = fabs(inputSampleL);
                    if (bridgerectifier > 1.5707963300000001_f64) {
                        bridgerectifier = 1.5707963300000001_f64;
                    }
                    if (thickness > ((0) as f64)) {
                        bridgerectifier = sin(bridgerectifier);
                    } else {
                        bridgerectifier = (((1) as f64) - cos(bridgerectifier));
                    }
                    if (inputSampleL > ((0) as f64)) {
                        inputSampleL =
                            ((inputSampleL * (((1) as f64) - out)) + (bridgerectifier * out));
                    } else {
                        inputSampleL =
                            ((inputSampleL * (((1) as f64) - out)) - (bridgerectifier * out));
                    }
                    if (clamp != 1_f64) {
                        inputSampleL *= clamp;
                    }
                    self.cR[((self.gcount).wrapping_add(499)) as usize] = {
                        let __t = (fabs(inputSampleR)
                            * (intensity
                                - ((((self.controlAposCR + self.controlBposCR)
                                    + self.controlAnegCR)
                                    + self.controlBnegCR)
                                    * powerSag)));
                        self.cR[(self.gcount) as usize] = __t;
                        __t
                    };
                    self.controlCR += (self.cR[(self.gcount) as usize] / ((offsetC) as f64));
                    self.controlCR -= (self.cR[((self.gcount).wrapping_add(offsetB)) as usize]
                        / ((offsetC) as f64));
                    self.controlCR -= 9.9999999999999995E-7_f64;
                    clamp = ((1) as f64);
                    if (self.controlCR < ((0) as f64)) {
                        self.controlCR = ((0) as f64);
                    }
                    if (self.controlCR > ((1) as f64)) {
                        clamp -= (self.controlCR - ((1) as f64));
                        self.controlCR = ((1) as f64);
                    }
                    if (clamp < 0.5_f64) {
                        clamp = 0.5_f64;
                    }
                    thickness = (((1_f64 - self.controlCR) * 2_f64) - 1_f64);
                    out = fabs(thickness);
                    bridgerectifier = fabs(inputSampleR);
                    if (bridgerectifier > 1.5707963300000001_f64) {
                        bridgerectifier = 1.5707963300000001_f64;
                    }
                    if (thickness > ((0) as f64)) {
                        bridgerectifier = sin(bridgerectifier);
                    } else {
                        bridgerectifier = (((1) as f64) - cos(bridgerectifier));
                    }
                    if (inputSampleR > ((0) as f64)) {
                        inputSampleR =
                            ((inputSampleR * (((1) as f64) - out)) + (bridgerectifier * out));
                    } else {
                        inputSampleR =
                            ((inputSampleR * (((1) as f64) - out)) - (bridgerectifier * out));
                    }
                    if (clamp != 1_f64) {
                        inputSampleR *= clamp;
                    }
                    inputpos = (((inputSampleL * fpOld) + (self.avgCL * fpNew)) + 1_f64);
                    self.avgCL = inputSampleL;
                    if (inputpos < 0.001_f64) {
                        inputpos = 0.001_f64;
                    }
                    outputpos = (inputpos / 2_f64);
                    if (outputpos > 1_f64) {
                        outputpos = 1_f64;
                    }
                    inputpos *= inputpos;
                    dynamicRemainder = (remainderC * (inputpos + 1_f64));
                    if (dynamicRemainder > 1_f64) {
                        dynamicRemainder = 1_f64;
                    }
                    dynamicDivisor = (1_f64 - dynamicRemainder);
                    self.targetposCL *= dynamicDivisor;
                    self.targetposCL += (inputpos * dynamicRemainder);
                    calcpos = pow((1_f64 / self.targetposCL), ((2) as f64));
                    inputneg = ((((-inputSampleL) * fpOld) + (self.nvgCL * fpNew)) + 1_f64);
                    self.nvgCL = (-inputSampleL);
                    if (inputneg < 0.001_f64) {
                        inputneg = 0.001_f64;
                    }
                    outputneg = (inputneg / 2_f64);
                    if (outputneg > 1_f64) {
                        outputneg = 1_f64;
                    }
                    inputneg *= inputneg;
                    dynamicRemainder = (remainderC * (inputneg + 1_f64));
                    if (dynamicRemainder > 1_f64) {
                        dynamicRemainder = 1_f64;
                    }
                    dynamicDivisor = (1_f64 - dynamicRemainder);
                    self.targetnegCL *= dynamicDivisor;
                    self.targetnegCL += (inputneg * dynamicRemainder);
                    calcneg = pow((1_f64 / self.targetnegCL), ((2) as f64));
                    if (inputSampleL > ((0) as f64)) {
                        if (((true) as i32) == ((self.fpFlip) as i32)) {
                            self.controlAposCL *= divisorC;
                            self.controlAposCL += (calcpos * remainderC);
                            if (self.controlAposCR > self.controlAposCL) {
                                self.controlAposCR =
                                    ((self.controlAposCR + self.controlAposCL) * 0.5_f64);
                            }
                        } else {
                            self.controlBposCL *= divisorC;
                            self.controlBposCL += (calcpos * remainderC);
                            if (self.controlBposCR > self.controlBposCL) {
                                self.controlBposCR =
                                    ((self.controlBposCR + self.controlBposCL) * 0.5_f64);
                            }
                        }
                    } else {
                        if (((true) as i32) == ((self.fpFlip) as i32)) {
                            self.controlAnegCL *= divisorC;
                            self.controlAnegCL += (calcneg * remainderC);
                            if (self.controlAnegCR > self.controlAnegCL) {
                                self.controlAnegCR =
                                    ((self.controlAnegCR + self.controlAnegCL) * 0.5_f64);
                            }
                        } else {
                            self.controlBnegCL *= divisorC;
                            self.controlBnegCL += (calcneg * remainderC);
                            if (self.controlBnegCR > self.controlBnegCL) {
                                self.controlBnegCR =
                                    ((self.controlBnegCR + self.controlBnegCL) * 0.5_f64);
                            }
                        }
                    }
                    if (((true) as i32) == ((self.fpFlip) as i32)) {
                        totalmultiplier =
                            ((self.controlAposCL * outputpos) + (self.controlAnegCL * outputneg));
                    } else {
                        totalmultiplier =
                            ((self.controlBposCL * outputpos) + (self.controlBnegCL * outputneg));
                    }
                    if (totalmultiplier != 1_f64) {
                        inputSampleL *= totalmultiplier;
                    }
                    if (inputSampleL > 36_f64) {
                        inputSampleL = 36_f64;
                    }
                    if (inputSampleL < (-36_f64)) {
                        inputSampleL = (-36_f64);
                    }
                    outSampleCL = (inputSampleL / compoutgain);
                    inputpos = (((inputSampleR * fpOld) + (self.avgCR * fpNew)) + 1_f64);
                    self.avgCR = inputSampleR;
                    if (inputpos < 0.001_f64) {
                        inputpos = 0.001_f64;
                    }
                    outputpos = (inputpos / 2_f64);
                    if (outputpos > 1_f64) {
                        outputpos = 1_f64;
                    }
                    inputpos *= inputpos;
                    dynamicRemainder = (remainderC * (inputpos + 1_f64));
                    if (dynamicRemainder > 1_f64) {
                        dynamicRemainder = 1_f64;
                    }
                    dynamicDivisor = (1_f64 - dynamicRemainder);
                    self.targetposCL *= dynamicDivisor;
                    self.targetposCL += (inputpos * dynamicRemainder);
                    calcpos = pow((1_f64 / self.targetposCR), ((2) as f64));
                    inputneg = ((((-inputSampleR) * fpOld) + (self.nvgCR * fpNew)) + 1_f64);
                    self.nvgCR = (-inputSampleR);
                    if (inputneg < 0.001_f64) {
                        inputneg = 0.001_f64;
                    }
                    outputneg = (inputneg / 2_f64);
                    if (outputneg > 1_f64) {
                        outputneg = 1_f64;
                    }
                    inputneg *= inputneg;
                    dynamicRemainder = (remainderC * (inputneg + 1_f64));
                    if (dynamicRemainder > 1_f64) {
                        dynamicRemainder = 1_f64;
                    }
                    dynamicDivisor = (1_f64 - dynamicRemainder);
                    self.targetnegCR *= dynamicDivisor;
                    self.targetnegCR += (inputneg * dynamicRemainder);
                    calcneg = pow((1_f64 / self.targetnegCR), ((2) as f64));
                    if (inputSampleR > ((0) as f64)) {
                        if (((true) as i32) == ((self.fpFlip) as i32)) {
                            self.controlAposCR *= divisorC;
                            self.controlAposCR += (calcpos * remainderC);
                            if (self.controlAposCL > self.controlAposCR) {
                                self.controlAposCL =
                                    ((self.controlAposCR + self.controlAposCL) * 0.5_f64);
                            }
                        } else {
                            self.controlBposCR *= divisorC;
                            self.controlBposCR += (calcpos * remainderC);
                            if (self.controlBposCL > self.controlBposCR) {
                                self.controlBposCL =
                                    ((self.controlBposCR + self.controlBposCL) * 0.5_f64);
                            }
                        }
                    } else {
                        if (((true) as i32) == ((self.fpFlip) as i32)) {
                            self.controlAnegCR *= divisorC;
                            self.controlAnegCR += (calcneg * remainderC);
                            if (self.controlAnegCL > self.controlAnegCR) {
                                self.controlAnegCL =
                                    ((self.controlAnegCR + self.controlAnegCL) * 0.5_f64);
                            }
                        } else {
                            self.controlBnegCR *= divisorC;
                            self.controlBnegCR += (calcneg * remainderC);
                            if (self.controlBnegCL > self.controlBnegCR) {
                                self.controlBnegCL =
                                    ((self.controlBnegCR + self.controlBnegCL) * 0.5_f64);
                            }
                        }
                    }
                    if (((true) as i32) == ((self.fpFlip) as i32)) {
                        totalmultiplier =
                            ((self.controlAposCR * outputpos) + (self.controlAnegCR * outputneg));
                    } else {
                        totalmultiplier =
                            ((self.controlBposCR * outputpos) + (self.controlBnegCR * outputneg));
                    }
                    if (totalmultiplier != 1_f64) {
                        inputSampleR *= totalmultiplier;
                    }
                    if (inputSampleR > 36_f64) {
                        inputSampleR = 36_f64;
                    }
                    if (inputSampleR < (-36_f64)) {
                        inputSampleR = (-36_f64);
                    }
                    outSampleCR = (inputSampleR / compoutgain);
                }
            }
            'sw1: {
                let __sw = ratioselector;
                match __sw {
                    0 => {
                        inputSampleL = ((((drySampleL) as f64) * invRatio) + (outSampleAL * ratio));
                        inputSampleR = ((((drySampleR) as f64) * invRatio) + (outSampleAR * ratio));
                        break 'sw1;
                    }
                    1 => {
                        inputSampleL = ((outSampleAL * invRatio) + (outSampleBL * ratio));
                        inputSampleR = ((outSampleAR * invRatio) + (outSampleBR * ratio));
                        break 'sw1;
                    }
                    _ => {
                        inputSampleL = ((outSampleBL * invRatio) + (outSampleCL * ratio));
                        inputSampleR = ((outSampleBR * invRatio) + (outSampleCR * ratio));
                        break 'sw1;
                    }
                }
            }
            if (outputgain != 1_f64) {
                inputSampleL *= outputgain;
                inputSampleR *= outputgain;
            }
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (((drySampleL) as f64) * dry));
                inputSampleR = ((inputSampleR * wet) + (((drySampleR) as f64) * dry));
            }
            self.fpFlip = (!self.fpFlip);
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
