// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Slew: port of `libs/airwindows/src/{Slew.h, Slew.cpp, SlewProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 1;

pub struct Slew {
    pub base: AwBase,
    A: f32,
    lastSampleL: f64,
    lastSampleR: f64,
}

impl Slew {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Slew {
            base: AwBase::new(1),
            A: 0.0,
            lastSampleL: 0.0,
            lastSampleR: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.lastSampleL = 0_f64;
        self.lastSampleR = 0_f64;
        self.A = ((0) as f32);
    }
}

impl AirWin for Slew {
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
                _ => {
                    break 'sw1;
                }
            }
        }
        return ((0_f64) as f32);
    }

    fn get_parameter_name(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "Clamping");
    }

    fn get_parameter_display(
        &mut self,
        mut index: i32,
        text: &mut String,
        mut extVal: f32,
        mut isExternal: bool,
    ) {
        self.base.float2string(
            ((((if isExternal { extVal } else { self.A }) as f64) * 100_f64) as f32),
            text,
        );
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
        let mut outputSampleL: f64 = 0.0;
        let mut outputSampleR: f64 = 0.0;
        let mut clamp: f64 = 0.0;
        let mut threshold: f64 =
            (pow(((((1) as f32) - self.A) as f64), ((4) as f64)) / overallscale);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            clamp = (inputSampleL - self.lastSampleL);
            outputSampleL = inputSampleL;
            if (clamp > threshold) {
                outputSampleL = (self.lastSampleL + threshold);
            }
            if ((-clamp) > threshold) {
                outputSampleL = (self.lastSampleL - threshold);
            }
            self.lastSampleL = outputSampleL;
            clamp = (inputSampleR - self.lastSampleR);
            outputSampleR = inputSampleR;
            if (clamp > threshold) {
                outputSampleR = (self.lastSampleR + threshold);
            }
            if ((-clamp) > threshold) {
                outputSampleR = (self.lastSampleR - threshold);
            }
            self.lastSampleR = outputSampleR;
            outputs0[out1] = ((outputSampleL) as f32);
            outputs1[out2] = ((outputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
