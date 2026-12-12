// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Fracture: port of `libs/airwindows/src/{Fracture.h, Fracture.cpp, FractureProc.cpp}` as shipped in Surge XT.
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

pub struct Fracture {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl Fracture {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Fracture {
            base: AwBase::new(4),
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
        self.A = ((0.25_f64) as f32);
        self.B = ((0_f64) as f32);
        self.C = ((1_f64) as f32);
        self.D = ((1_f64) as f32);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Fracture {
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
                    vst_strncpy(text, "Fracture");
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
        match index {
            0 => {
                // let's not show 12.04 dB but clamp it at 12.00 dB just for display
                let mut v: f32 = (((if isExternal { extVal } else { self.A }) as f64) * 4.0) as f32;
                if (v as f64) > 3.983 {
                    v = 3.983_f64 as f32;
                }
                self.base.db2string(v, text);
            }
            1 => {
                // upstream reads the live value B here, not EXTV(B)
                let txt = alloc::format!("{}x", floor(1.0_f64 + ((self.B as f64) * 3.999)) as i32);
                vst_strncpy(text, &txt);
            }
            2 => self
                .base
                .db2string(if isExternal { extVal } else { self.C }, text),
            3 => self
                .base
                .float2string(if isExternal { extVal } else { self.D }, text),
            _ => {}
        }
    }

    fn get_integral_display_for_value(
        &mut self,
        mut index: i32,
        mut value: f32,
        text: &mut String,
    ) {
        let txt = alloc::format!("{}x", floor(1.0_f64 + ((value as f64) * 3.999)) as i32);
        vst_strncpy(text, &txt);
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
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 2);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    (*f) = ((((string2db(str, ((v) as f32))) as f64) * 0.25_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                {
                    (*f) = string2db(str, ((v) as f32));
                    break 'sw1;
                }
            }
            if __ft || !__any {
                __ft = true;
                {
                    (*f) = ((v / 100_f64) as f32);
                    break 'sw1;
                }
            }
        }
        return true;
    }

    fn is_parameter_integral(&mut self, mut index: i32) -> bool {
        return (index == 1);
    }

    fn parameter_integral_upper_bound(&mut self, mut index: i32) -> i32 {
        return 3;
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
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                3 => {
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
        let mut density: f64 = ((self.A * ((4) as f32)) as f64);
        let mut fracture: f64 =
            (((((self.B) as f64) * 2.9990000000000001_f64) + ((1) as f64)) * 3.14159265358979_f64);
        let mut output: f64 = ((self.C) as f64);
        let mut wet: f64 = ((self.D) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut bridgerectifier: f64 = 0.0;
        density = (density * fabs(density));
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            inputSampleL *= density;
            inputSampleR *= density;
            bridgerectifier = (fabs(inputSampleL) * fracture);
            if (bridgerectifier > fracture) {
                bridgerectifier = fracture;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = bridgerectifier;
            } else {
                inputSampleL = (-bridgerectifier);
            }
            bridgerectifier = (fabs(inputSampleR) * fracture);
            if (bridgerectifier > fracture) {
                bridgerectifier = fracture;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = bridgerectifier;
            } else {
                inputSampleR = (-bridgerectifier);
            }
            inputSampleL *= output;
            inputSampleR *= output;
            inputSampleL = ((drySampleL * dry) + (inputSampleL * wet));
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
