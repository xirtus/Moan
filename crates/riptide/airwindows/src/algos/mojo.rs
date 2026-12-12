// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Mojo: port of `libs/airwindows/src/{Mojo.h, Mojo.cpp, MojoProc.cpp}` as shipped in Surge XT.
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

pub struct Mojo {
    pub base: AwBase,
    fpd: u32,
    A: f32,
}

impl Mojo {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Mojo {
            base: AwBase::new(1),
            fpd: 0,
            A: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.fpd = ((17) as u32);
    }
}

impl AirWin for Mojo {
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
        vst_strncpy(text, "Input Gain");
    }

    fn get_parameter_display(
        &mut self,
        mut index: i32,
        text: &mut String,
        mut extVal: f32,
        mut isExternal: bool,
    ) {
        self.base.float2string(
            (((((if isExternal { extVal } else { self.A }) as f64) * 24_f64) - 12_f64) as f32),
            text,
        );
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        (*f) = (((v + 12_f64) / 24_f64) as f32);
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return (index == 0);
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "dB");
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
        let mut gain: f64 = pow(10_f64, (((((self.A) as f64) * 24_f64) - 12_f64) / 20_f64));
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            if (gain != 1_f64) {
                inputSampleL *= gain;
                inputSampleR *= gain;
            }
            let mut mojo: f64 = pow(fabs(inputSampleL), 0.25_f64);
            if (mojo > 0_f64) {
                inputSampleL = ((sin((((inputSampleL * mojo) * 3.1415926535897931_f64) * 0.5_f64))
                    / mojo)
                    * 0.98765432099999994_f64);
            }
            mojo = pow(fabs(inputSampleR), 0.25_f64);
            if (mojo > 0_f64) {
                inputSampleR = ((sin((((inputSampleR * mojo) * 3.1415926535897931_f64) * 0.5_f64))
                    / mojo)
                    * 0.98765432099999994_f64);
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
