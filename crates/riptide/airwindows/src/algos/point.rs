// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Point: port of `libs/airwindows/src/{Point.h, Point.cpp, PointProc.cpp}` as shipped in Surge XT.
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

pub struct Point {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    fpFlip: bool,
    nibAL: f64,
    nobAL: f64,
    nibBL: f64,
    nobBL: f64,
    nibAR: f64,
    nobAR: f64,
    nibBR: f64,
    nobBR: f64,
    A: f32,
    B: f32,
    C: f32,
}

impl Point {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Point {
            base: AwBase::new(3),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            fpFlip: false,
            nibAL: 0.0,
            nobAL: 0.0,
            nibBL: 0.0,
            nobBL: 0.0,
            nibAR: 0.0,
            nobAR: 0.0,
            nibBR: 0.0,
            nobBR: 0.0,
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
        self.nibAL = 0_f64;
        self.nobAL = 0_f64;
        self.nibBL = 0_f64;
        self.nobBL = 0_f64;
        self.nibAR = 0_f64;
        self.nobAR = 0_f64;
        self.nibBR = 0_f64;
        self.nobBR = 0_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
        self.fpFlip = true;
    }
}

impl AirWin for Point {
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
                    vst_strncpy(text, "Transient Shape");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Reaction Speed");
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
                        (((((if isExternal { extVal } else { self.B }) as f64) * 200_f64) - 100_f64)
                            as f32),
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
                0 => {
                    (*f) = (((v + 12_f64) / 24_f64) as f32);
                    break 'sw1;
                }
                1 => {
                    (*f) = (((v + 100_f64) / 200_f64) as f32);
                    break 'sw1;
                }
                _ => {
                    (*f) = ((v / 100_f64) as f32);
                    break 'sw1;
                }
            }
        }
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return (index != 2);
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index == 0) {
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
        let mut in1: usize = 0;
        let mut in2: usize = 0;
        let mut out1: usize = 0;
        let mut out2: usize = 0;
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut gaintrim: f64 = pow(
            10_f64,
            (((((self.A) as f64) * 24_f64) - 12_f64) / ((20) as f64)),
        );
        let mut nibDiv: f64 =
            (((1) as f64) / pow((((self.C) as f64) + 0.20000000000000001_f64), ((7) as f64)));
        nibDiv /= overallscale;
        let mut nobDiv: f64 = 0.0;
        if (((((self.B) as f64) * 2_f64) - 1_f64) > ((0) as f64)) {
            nobDiv = (nibDiv / (1.0009999999999999_f64 - ((((self.B) as f64) * 2_f64) - 1_f64)));
        } else {
            nobDiv = (nibDiv
                * (1.0009999999999999_f64
                    - pow(
                        (((((self.B) as f64) * 2_f64) - 1_f64) * 0.75_f64),
                        ((2) as f64),
                    )));
        }
        let mut nibnobFactor: f64 = 0_f64;
        let mut absolute: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            inputSampleL *= gaintrim;
            absolute = fabs(inputSampleL);
            if self.fpFlip {
                self.nibAL = (self.nibAL + (absolute / nibDiv));
                self.nibAL = (self.nibAL / (((1) as f64) + (((1) as f64) / nibDiv)));
                self.nobAL = (self.nobAL + (absolute / nobDiv));
                self.nobAL = (self.nobAL / (((1) as f64) + (((1) as f64) / nobDiv)));
                if (self.nobAL > ((0) as f64)) {
                    nibnobFactor = (self.nibAL / self.nobAL);
                }
            } else {
                self.nibBL = (self.nibBL + (absolute / nibDiv));
                self.nibBL = (self.nibBL / (((1) as f64) + (((1) as f64) / nibDiv)));
                self.nobBL = (self.nobBL + (absolute / nobDiv));
                self.nobBL = (self.nobBL / (((1) as f64) + (((1) as f64) / nobDiv)));
                if (self.nobBL > ((0) as f64)) {
                    nibnobFactor = (self.nibBL / self.nobBL);
                }
            }
            inputSampleL *= nibnobFactor;
            inputSampleR *= gaintrim;
            absolute = fabs(inputSampleR);
            if self.fpFlip {
                self.nibAR = (self.nibAR + (absolute / nibDiv));
                self.nibAR = (self.nibAR / (((1) as f64) + (((1) as f64) / nibDiv)));
                self.nobAR = (self.nobAR + (absolute / nobDiv));
                self.nobAR = (self.nobAR / (((1) as f64) + (((1) as f64) / nobDiv)));
                if (self.nobAR > ((0) as f64)) {
                    nibnobFactor = (self.nibAR / self.nobAR);
                }
            } else {
                self.nibBR = (self.nibBR + (absolute / nibDiv));
                self.nibBR = (self.nibBR / (((1) as f64) + (((1) as f64) / nibDiv)));
                self.nobBR = (self.nobBR + (absolute / nobDiv));
                self.nobBR = (self.nobBR / (((1) as f64) + (((1) as f64) / nobDiv)));
                if (self.nobBR > ((0) as f64)) {
                    nibnobFactor = (self.nibBR / self.nobBR);
                }
            }
            inputSampleR *= nibnobFactor;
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
