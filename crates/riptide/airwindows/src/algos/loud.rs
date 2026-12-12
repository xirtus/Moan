// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Loud: port of `libs/airwindows/src/{Loud.h, Loud.cpp, LoudProc.cpp}` as shipped in Surge XT.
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

pub struct Loud {
    pub base: AwBase,
    lastSampleL: f64,
    lastSampleR: f64,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
}

impl Loud {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Loud {
            base: AwBase::new(3),
            lastSampleL: 0_f64,
            lastSampleR: 0_f64,
            fpNShapeL: 0_f64,
            fpNShapeR: 0_f64,
            A: 0.0,
            B: 0.0,
            C: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((1_f64) as f32);
        self.C = ((1_f64) as f32);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Loud {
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
                    vst_strncpy(text, "Boost");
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
            match __sw {
                0 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.A }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base
                        .float2string((if isExternal { extVal } else { self.B }), text);
                    break 'sw1;
                }
                2 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.C }) as f64) * 100_f64) as f32),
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
        if (index == 1) {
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
        if (index == 1) {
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
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut boost: f64 = pow((((self.A) as f64) + 1_f64), ((5) as f64));
        let mut output: f64 = ((self.B) as f64);
        let mut wet: f64 = ((self.C) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut clamp: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            inputSampleL *= boost;
            clamp = (inputSampleL - self.lastSampleL);
            if (clamp > ((0) as f64)) {
                inputSampleL = (-(inputSampleL - 1_f64));
                inputSampleL *= 1.2566108_f64;
                if (inputSampleL < 0_f64) {
                    inputSampleL = 0_f64;
                }
                if (inputSampleL > 3.141527_f64) {
                    inputSampleL = 3.141527_f64;
                }
                inputSampleL = (sin(inputSampleL) * overallscale);
                if (clamp > inputSampleL) {
                    clamp = inputSampleL;
                }
            }
            if (clamp < ((0) as f64)) {
                inputSampleL += 1_f64;
                inputSampleL *= 1.2566108_f64;
                if (inputSampleL < 0_f64) {
                    inputSampleL = 0_f64;
                }
                if (inputSampleL > 3.141527_f64) {
                    inputSampleL = 3.141527_f64;
                }
                inputSampleL = ((-sin(inputSampleL)) * overallscale);
                if (clamp < inputSampleL) {
                    clamp = inputSampleL;
                }
            }
            inputSampleL = (self.lastSampleL + clamp);
            self.lastSampleL = inputSampleL;
            inputSampleR *= boost;
            clamp = (inputSampleR - self.lastSampleR);
            if (clamp > ((0) as f64)) {
                inputSampleR = (-(inputSampleR - 1_f64));
                inputSampleR *= 1.2566108_f64;
                if (inputSampleR < 0_f64) {
                    inputSampleR = 0_f64;
                }
                if (inputSampleR > 3.141527_f64) {
                    inputSampleR = 3.141527_f64;
                }
                inputSampleR = (sin(inputSampleR) * overallscale);
                if (clamp > inputSampleR) {
                    clamp = inputSampleR;
                }
            }
            if (clamp < ((0) as f64)) {
                inputSampleR += 1_f64;
                inputSampleR *= 1.2566108_f64;
                if (inputSampleR < 0_f64) {
                    inputSampleR = 0_f64;
                }
                if (inputSampleR > 3.141527_f64) {
                    inputSampleR = 3.141527_f64;
                }
                inputSampleR = ((-sin(inputSampleR)) * overallscale);
                if (clamp < inputSampleR) {
                    clamp = inputSampleR;
                }
            }
            inputSampleR = (self.lastSampleR + clamp);
            self.lastSampleR = inputSampleR;
            if (output < 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
            }
            if (wet < 1_f64) {
                inputSampleL = ((drySampleL * dry) + (inputSampleL * wet));
                inputSampleR = ((drySampleR * dry) + (inputSampleR * wet));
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
