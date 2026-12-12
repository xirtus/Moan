// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows ButterComp2: port of `libs/airwindows/src/{ButterComp2.h, ButterComp2.cpp, ButterComp2Proc.cpp}` as shipped in Surge XT.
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

pub struct ButterComp2 {
    pub base: AwBase,
    controlAposL: f64,
    controlAnegL: f64,
    controlBposL: f64,
    controlBnegL: f64,
    targetposL: f64,
    targetnegL: f64,
    lastOutputL: f64,
    controlAposR: f64,
    controlAnegR: f64,
    controlBposR: f64,
    controlBnegR: f64,
    targetposR: f64,
    targetnegR: f64,
    lastOutputR: f64,
    flip: bool,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
}

impl ButterComp2 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(ButterComp2 {
            base: AwBase::new(3),
            controlAposL: 0.0,
            controlAnegL: 0.0,
            controlBposL: 0.0,
            controlBnegL: 0.0,
            targetposL: 0.0,
            targetnegL: 0.0,
            lastOutputL: 0.0,
            controlAposR: 0.0,
            controlAnegR: 0.0,
            controlBposR: 0.0,
            controlBnegR: 0.0,
            targetposR: 0.0,
            targetnegR: 0.0,
            lastOutputR: 0.0,
            flip: false,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.controlAposL = 1_f64;
        self.controlAnegL = 1_f64;
        self.controlBposL = 1_f64;
        self.controlBnegL = 1_f64;
        self.targetposL = 1_f64;
        self.targetnegL = 1_f64;
        self.lastOutputL = 0_f64;
        self.controlAposR = 1_f64;
        self.controlAnegR = 1_f64;
        self.controlBposR = 1_f64;
        self.controlBnegR = 1_f64;
        self.targetposR = 1_f64;
        self.targetnegR = 1_f64;
        self.lastOutputR = 0_f64;
        self.flip = false;
        self.A = ((0_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((1_f64) as f32);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for ButterComp2 {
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
                    vst_strncpy(text, "Compress");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                2 => {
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
            let __any = matches!(__sw, 0 | 1 | 2);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.A }) as f64) * 100_f64) as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                {
                    let mut v: f32 =
                        ((((if isExternal { extVal } else { self.B }) as f64) * 2_f64) as f32);
                    if (((v) as f64) > 1.996_f64) {
                        v = ((1.996_f64) as f32);
                    }
                    self.base.db2string(v, text);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.C }) as f64) * 100_f64) as f32),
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
        txt: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(txt);
        if (index == 1) {
            (*f) = ((((string2db(txt, ((v) as f32))) as f64) * 0.5_f64) as f32);
        } else {
            (*f) = ((v / 100_f64) as f32);
        }
        return true;
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                2 => {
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
        let mut inputgain: f64 = pow(10_f64, ((((self.A) as f64) * 14_f64) / 20_f64));
        let mut compfactor: f64 = (0.012_f64 * (((self.A) as f64) / 135_f64));
        let mut output: f64 = (((self.B) as f64) * 2_f64);
        let mut wet: f64 = ((self.C) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut outputgain: f64 = inputgain;
        outputgain -= 1_f64;
        outputgain /= 1.5_f64;
        outputgain += 1_f64;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            inputSampleL *= inputgain;
            inputSampleR *= inputgain;
            let mut divisor: f64 = (compfactor / (1_f64 + fabs(self.lastOutputL)));
            divisor /= overallscale;
            let mut remainder: f64 = divisor;
            divisor = (1_f64 - divisor);
            let mut inputposL: f64 = (inputSampleL + 1_f64);
            if (inputposL < 0_f64) {
                inputposL = 0_f64;
            }
            let mut outputposL: f64 = (inputposL / 2_f64);
            if (outputposL > 1_f64) {
                outputposL = 1_f64;
            }
            inputposL *= inputposL;
            self.targetposL *= divisor;
            self.targetposL += (inputposL * remainder);
            let mut calcposL: f64 = pow((1_f64 / self.targetposL), ((2) as f64));
            let mut inputnegL: f64 = ((-inputSampleL) + 1_f64);
            if (inputnegL < 0_f64) {
                inputnegL = 0_f64;
            }
            let mut outputnegL: f64 = (inputnegL / 2_f64);
            if (outputnegL > 1_f64) {
                outputnegL = 1_f64;
            }
            inputnegL *= inputnegL;
            self.targetnegL *= divisor;
            self.targetnegL += (inputnegL * remainder);
            let mut calcnegL: f64 = pow((1_f64 / self.targetnegL), ((2) as f64));
            if (inputSampleL > ((0) as f64)) {
                if self.flip {
                    self.controlAposL *= divisor;
                    self.controlAposL += (calcposL * remainder);
                } else {
                    self.controlBposL *= divisor;
                    self.controlBposL += (calcposL * remainder);
                }
            } else {
                if self.flip {
                    self.controlAnegL *= divisor;
                    self.controlAnegL += (calcnegL * remainder);
                } else {
                    self.controlBnegL *= divisor;
                    self.controlBnegL += (calcnegL * remainder);
                }
            }
            divisor = (compfactor / (1_f64 + fabs(self.lastOutputR)));
            divisor /= overallscale;
            remainder = divisor;
            divisor = (1_f64 - divisor);
            let mut inputposR: f64 = (inputSampleR + 1_f64);
            if (inputposR < 0_f64) {
                inputposR = 0_f64;
            }
            let mut outputposR: f64 = (inputposR / 2_f64);
            if (outputposR > 1_f64) {
                outputposR = 1_f64;
            }
            inputposR *= inputposR;
            self.targetposR *= divisor;
            self.targetposR += (inputposR * remainder);
            let mut calcposR: f64 = pow((1_f64 / self.targetposR), ((2) as f64));
            let mut inputnegR: f64 = ((-inputSampleR) + 1_f64);
            if (inputnegR < 0_f64) {
                inputnegR = 0_f64;
            }
            let mut outputnegR: f64 = (inputnegR / 2_f64);
            if (outputnegR > 1_f64) {
                outputnegR = 1_f64;
            }
            inputnegR *= inputnegR;
            self.targetnegR *= divisor;
            self.targetnegR += (inputnegR * remainder);
            let mut calcnegR: f64 = pow((1_f64 / self.targetnegR), ((2) as f64));
            if (inputSampleR > ((0) as f64)) {
                if self.flip {
                    self.controlAposR *= divisor;
                    self.controlAposR += (calcposR * remainder);
                } else {
                    self.controlBposR *= divisor;
                    self.controlBposR += (calcposR * remainder);
                }
            } else {
                if self.flip {
                    self.controlAnegR *= divisor;
                    self.controlAnegR += (calcnegR * remainder);
                } else {
                    self.controlBnegR *= divisor;
                    self.controlBnegR += (calcnegR * remainder);
                }
            }
            let mut totalmultiplierL: f64 = 0.0;
            let mut totalmultiplierR: f64 = 0.0;
            if self.flip {
                totalmultiplierL =
                    ((self.controlAposL * outputposL) + (self.controlAnegL * outputnegL));
                totalmultiplierR =
                    ((self.controlAposR * outputposR) + (self.controlAnegR * outputnegR));
            } else {
                totalmultiplierL =
                    ((self.controlBposL * outputposL) + (self.controlBnegL * outputnegL));
                totalmultiplierR =
                    ((self.controlBposR * outputposR) + (self.controlBnegR * outputnegR));
            }
            inputSampleL *= totalmultiplierL;
            inputSampleL /= outputgain;
            inputSampleR *= totalmultiplierR;
            inputSampleR /= outputgain;
            if (output != 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
            }
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * dry));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * dry));
            }
            self.lastOutputL = inputSampleL;
            self.lastOutputR = inputSampleR;
            self.flip = (!self.flip);
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
