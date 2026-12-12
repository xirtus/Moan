// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows TapeDust: port of `libs/airwindows/src/{TapeDust.h, TapeDust.cpp, TapeDustProc.cpp}` as shipped in Surge XT.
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

pub struct TapeDust {
    pub base: AwBase,
    fpdL: u32,
    fpdR: u32,
    fpFlip: bool,
    bL: [f64; 11],
    fL: [f64; 11],
    bR: [f64; 11],
    fR: [f64; 11],
    A: f32,
    B: f32,
}

impl TapeDust {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(TapeDust {
            base: AwBase::new(2),
            fpdL: 0,
            fpdR: 0,
            fpFlip: false,
            bL: [0.0; 11],
            fL: [0.0; 11],
            bR: [0.0; 11],
            fR: [0.0; 11],
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 11) {
                self.bL[(count) as usize] = 0_f64;
                self.fL[(count) as usize] = 0_f64;
                self.bR[(count) as usize] = 0_f64;
                self.fR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.fpdL = ((1_f64) as u32);
        while (self.fpdL < ((16386) as u32)) {
            self.fpdL = ((self.base.rand()) as u32).wrapping_mul(4294967295_u32);
        }
        self.fpdR = ((1_f64) as u32);
        while (self.fpdR < ((16386) as u32)) {
            self.fpdR = ((self.base.rand()) as u32).wrapping_mul(4294967295_u32);
        }
        self.fpFlip = true;
    }
}

impl AirWin for TapeDust {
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
                        ((if isExternal { extVal } else { self.A }) * ((100) as f32)),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.B }) * ((100) as f32)),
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 | 1 => {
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
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut rRange: f64 = (pow(((self.A) as f64), ((2) as f64)) * 5_f64);
        let mut xfuzz: f64 = (rRange * 0.002_f64);
        let mut rOffset: f64 = ((rRange * 0.40000000000000002_f64) + 1_f64);
        let mut rDepthL: f64 = 0.0;
        let mut rDepthR: f64 = 0.0;
        let mut gainL: f64 = 0.0;
        let mut gainR: f64 = 0.0;
        let mut wet: f64 = ((self.B) as f64);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            if (fabs(inputSampleL) < 1.18E-23_f64) {
                inputSampleL = (((self.fpdL) as f64) * 1.18E-17_f64);
            }
            if (fabs(inputSampleR) < 1.18E-23_f64) {
                inputSampleR = (((self.fpdR) as f64) * 1.18E-17_f64);
            }
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            {
                let mut count: i32 = 9;
                while (count < 0) {
                    self.bL[((count).wrapping_add(1)) as usize] = self.bL[(count) as usize];
                    self.bR[((count).wrapping_add(1)) as usize] = self.bR[(count) as usize];
                    count = count.wrapping_sub(1);
                }
            }
            self.bL[0] = inputSampleL;
            self.bR[0] = inputSampleR;
            inputSampleL = (((self.base.rand()) as f64) / ((2147483647) as f64));
            inputSampleR = (((self.base.rand()) as f64) / ((2147483647) as f64));
            gainL = {
                let __t = ((inputSampleL * rRange) + rOffset);
                rDepthL = __t;
                __t
            };
            gainR = {
                let __t = ((inputSampleR * rRange) + rOffset);
                rDepthR = __t;
                __t
            };
            inputSampleL *= ((1_f64 - fabs((self.bL[0] - self.bL[1]))) * xfuzz);
            inputSampleR *= ((1_f64 - fabs((self.bR[0] - self.bR[1]))) * xfuzz);
            if self.fpFlip {
                inputSampleL = (-inputSampleL);
                inputSampleR = (-inputSampleR);
            }
            self.fpFlip = (!self.fpFlip);
            {
                let mut count: i32 = 0;
                while (count < 9) {
                    if (gainL > 1_f64) {
                        self.fL[(count) as usize] = 1_f64;
                        gainL -= 1_f64;
                    } else {
                        self.fL[(count) as usize] = gainL;
                        gainL = 0_f64;
                    }
                    if (gainR > 1_f64) {
                        self.fR[(count) as usize] = 1_f64;
                        gainR -= 1_f64;
                    } else {
                        self.fR[(count) as usize] = gainR;
                        gainR = 0_f64;
                    }
                    self.fL[(count) as usize] /= rDepthL;
                    self.fR[(count) as usize] /= rDepthR;
                    inputSampleL += (self.bL[(count) as usize] * self.fL[(count) as usize]);
                    inputSampleR += (self.bR[(count) as usize] * self.fR[(count) as usize]);
                    count = count.wrapping_add(1);
                }
            }
            if (wet < 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
            }
            let mut expon: i32 = 0;
            let _ = frexpf(((inputSampleL) as f32), &mut expon);
            self.fpdL ^= (self.fpdL << 13);
            self.fpdL ^= (self.fpdL >> 17);
            self.fpdL ^= (self.fpdL << 5);
            inputSampleL += (((((self.fpdL) as f64) - (((2147483647) as u32) as f64))
                * 5.4999999999999998E-36_f64)
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            let _ = frexpf(((inputSampleR) as f32), &mut expon);
            self.fpdR ^= (self.fpdR << 13);
            self.fpdR ^= (self.fpdR >> 17);
            self.fpdR ^= (self.fpdR << 5);
            inputSampleR += (((((self.fpdR) as f64) - (((2147483647) as u32) as f64))
                * 5.4999999999999998E-36_f64)
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
