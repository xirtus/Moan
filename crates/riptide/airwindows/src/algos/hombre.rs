// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Hombre: port of `libs/airwindows/src/{Hombre.h, Hombre.cpp, HombreProc.cpp}` as shipped in Surge XT.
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

pub struct Hombre {
    pub base: AwBase,
    pL: Vec<f64>,
    pR: Vec<f64>,
    slide: f64,
    gcount: i32,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
}

impl Hombre {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Hombre {
            base: AwBase::new(2),
            pL: vec![0.0; 4001],
            pR: vec![0.0; 4001],
            slide: 0.0,
            gcount: 0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.42099999999999999_f64) as f32);
        self.B = ((0.5_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 4000) {
                self.pL[(count) as usize] = 0_f64;
                self.pR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.gcount = 0;
        self.slide = 0.42099999999999999_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Hombre {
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
                    vst_strncpy(text, "Voicing");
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
        let mut target: f64 = ((self.A) as f64);
        let mut offsetA: f64 = 0.0;
        let mut offsetB: f64 = 0.0;
        let mut widthA: i32 = ((1_f64 * overallscale) as i32);
        let mut widthB: i32 = ((7_f64 * overallscale) as i32);
        let mut wet: f64 = ((self.B) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut totalL: f64 = 0.0;
        let mut totalR: f64 = 0.0;
        let mut count: i32 = 0;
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
            self.slide =
                ((self.slide * 0.99970000000000003_f64) + (target * 2.9999999999999997E-4_f64));
            offsetA = (((pow(self.slide, ((2) as f64))) * ((77) as f64)) + 3.2000000000000002_f64);
            offsetB = ((3.8500000000000001_f64 * offsetA) + ((41) as f64));
            offsetA *= overallscale;
            offsetB *= overallscale;
            if ((self.gcount < 1) || (self.gcount > 2000)) {
                self.gcount = 2000;
            }
            count = self.gcount;
            self.pL[((count).wrapping_add(2000)) as usize] = {
                let __t = inputSampleL;
                self.pL[(count) as usize] = __t;
                __t
            };
            self.pR[((count).wrapping_add(2000)) as usize] = {
                let __t = inputSampleR;
                self.pR[(count) as usize] = __t;
                __t
            };
            count = ((((self.gcount) as f64) + floor(offsetA)) as i32);
            totalL = (self.pL[(count) as usize] * 0.39100000000000001_f64);
            totalL += self.pL[((count).wrapping_add(widthA)) as usize];
            totalL += (self.pL[(((count).wrapping_add(widthA)).wrapping_add(widthA)) as usize]
                * 0.39100000000000001_f64);
            totalR = (self.pR[(count) as usize] * 0.39100000000000001_f64);
            totalR += self.pR[((count).wrapping_add(widthA)) as usize];
            totalR += (self.pR[(((count).wrapping_add(widthA)).wrapping_add(widthA)) as usize]
                * 0.39100000000000001_f64);
            inputSampleL += (totalL * 0.27400000000000002_f64);
            inputSampleR += (totalR * 0.27400000000000002_f64);
            count = ((((self.gcount) as f64) + floor(offsetB)) as i32);
            totalL = (self.pL[(count) as usize] * 0.91800000000000004_f64);
            totalL += self.pL[((count).wrapping_add(widthB)) as usize];
            totalL += (self.pL[(((count).wrapping_add(widthB)).wrapping_add(widthB)) as usize]
                * 0.91800000000000004_f64);
            totalR = (self.pR[(count) as usize] * 0.91800000000000004_f64);
            totalR += self.pR[((count).wrapping_add(widthB)) as usize];
            totalR += (self.pR[(((count).wrapping_add(widthB)).wrapping_add(widthB)) as usize]
                * 0.91800000000000004_f64);
            inputSampleL -= (totalL * 0.629_f64);
            inputSampleR -= (totalR * 0.629_f64);
            inputSampleL /= ((4) as f64);
            inputSampleR /= ((4) as f64);
            self.gcount = self.gcount.wrapping_sub(1);
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * dry));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * dry));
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
