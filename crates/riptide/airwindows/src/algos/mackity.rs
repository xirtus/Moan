// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Mackity: port of `libs/airwindows/src/{Mackity.h, Mackity.cpp, MackityProc.cpp}` as shipped in Surge XT.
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

pub struct Mackity {
    pub base: AwBase,
    iirSampleAL: f64,
    iirSampleBL: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    biquadA: [f64; 15],
    biquadB: [f64; 15],
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
}

impl Mackity {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Mackity {
            base: AwBase::new(2),
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            biquadA: [0.0; 15],
            biquadB: [0.0; 15],
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.10000000000000001_f64) as f32);
        self.B = ((1_f64) as f32);
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        {
            let mut x: i32 = 0;
            while (x < 15) {
                self.biquadA[(x) as usize] = 0_f64;
                self.biquadB[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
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
    }
}

impl AirWin for Mackity {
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
                    vst_strncpy(text, "In Trim");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Out Pad");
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
                0 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "%");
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
        let mut inTrim: f64 = (((self.A) as f64) * 10_f64);
        let mut outPad: f64 = ((self.B) as f64);
        inTrim *= inTrim;
        let mut iirAmountA: f64 = (0.001860867_f64 / overallscale);
        let mut iirAmountB: f64 = (2.8749599999999999E-4_f64 / overallscale);
        self.biquadB[0] = {
            let __t = (19160_f64 / self.base.sr);
            self.biquadA[0] = __t;
            __t
        };
        self.biquadA[1] = 0.43168498168498198_f64;
        self.biquadB[1] = 1.1582298_f64;
        let mut K: f64 = tan((3.1415926535897931_f64 * self.biquadA[0]));
        let mut norm: f64 = (1_f64 / ((1_f64 + (K / self.biquadA[1])) + (K * K)));
        self.biquadA[2] = ((K * K) * norm);
        self.biquadA[3] = (2_f64 * self.biquadA[2]);
        self.biquadA[4] = self.biquadA[2];
        self.biquadA[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.biquadA[6] = (((1_f64 - (K / self.biquadA[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.biquadB[0]));
        norm = (1_f64 / ((1_f64 + (K / self.biquadB[1])) + (K * K)));
        self.biquadB[2] = ((K * K) * norm);
        self.biquadB[3] = (2_f64 * self.biquadB[2]);
        self.biquadB[4] = self.biquadB[2];
        self.biquadB[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.biquadB[6] = (((1_f64 - (K / self.biquadB[1])) + (K * K)) * norm);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            if (fabs(self.iirSampleAL) < 1.18E-37_f64) {
                self.iirSampleAL = 0_f64;
            }
            self.iirSampleAL =
                ((self.iirSampleAL * (1_f64 - iirAmountA)) + (inputSampleL * iirAmountA));
            inputSampleL -= self.iirSampleAL;
            if (fabs(self.iirSampleAR) < 1.18E-37_f64) {
                self.iirSampleAR = 0_f64;
            }
            self.iirSampleAR =
                ((self.iirSampleAR * (1_f64 - iirAmountA)) + (inputSampleR * iirAmountA));
            inputSampleR -= self.iirSampleAR;
            if (inTrim != 1_f64) {
                inputSampleL *= inTrim;
                inputSampleR *= inTrim;
            }
            let mut outSampleL: f64 = (((((self.biquadA[2] * inputSampleL)
                + (self.biquadA[3] * self.biquadA[7]))
                + (self.biquadA[4] * self.biquadA[8]))
                - (self.biquadA[5] * self.biquadA[9]))
                - (self.biquadA[6] * self.biquadA[10]));
            self.biquadA[8] = self.biquadA[7];
            self.biquadA[7] = inputSampleL;
            inputSampleL = outSampleL;
            self.biquadA[10] = self.biquadA[9];
            self.biquadA[9] = inputSampleL;
            let mut outSampleR: f64 = (((((self.biquadA[2] * inputSampleR)
                + (self.biquadA[3] * self.biquadA[11]))
                + (self.biquadA[4] * self.biquadA[12]))
                - (self.biquadA[5] * self.biquadA[13]))
                - (self.biquadA[6] * self.biquadA[14]));
            self.biquadA[12] = self.biquadA[11];
            self.biquadA[11] = inputSampleR;
            inputSampleR = outSampleR;
            self.biquadA[14] = self.biquadA[13];
            self.biquadA[13] = inputSampleR;
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            }
            inputSampleL -= (pow(inputSampleL, ((5) as f64)) * 0.17680000000000001_f64);
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            }
            inputSampleR -= (pow(inputSampleR, ((5) as f64)) * 0.17680000000000001_f64);
            outSampleL = (((((self.biquadB[2] * inputSampleL)
                + (self.biquadB[3] * self.biquadB[7]))
                + (self.biquadB[4] * self.biquadB[8]))
                - (self.biquadB[5] * self.biquadB[9]))
                - (self.biquadB[6] * self.biquadB[10]));
            self.biquadB[8] = self.biquadB[7];
            self.biquadB[7] = inputSampleL;
            inputSampleL = outSampleL;
            self.biquadB[10] = self.biquadB[9];
            self.biquadB[9] = inputSampleL;
            outSampleR = (((((self.biquadB[2] * inputSampleR)
                + (self.biquadB[3] * self.biquadB[11]))
                + (self.biquadB[4] * self.biquadB[12]))
                - (self.biquadB[5] * self.biquadB[13]))
                - (self.biquadB[6] * self.biquadB[14]));
            self.biquadB[12] = self.biquadB[11];
            self.biquadB[11] = inputSampleR;
            inputSampleR = outSampleR;
            self.biquadB[14] = self.biquadB[13];
            self.biquadB[13] = inputSampleR;
            if (fabs(self.iirSampleBL) < 1.18E-37_f64) {
                self.iirSampleBL = 0_f64;
            }
            self.iirSampleBL =
                ((self.iirSampleBL * (1_f64 - iirAmountB)) + (inputSampleL * iirAmountB));
            inputSampleL -= self.iirSampleBL;
            if (fabs(self.iirSampleBR) < 1.18E-37_f64) {
                self.iirSampleBR = 0_f64;
            }
            self.iirSampleBR =
                ((self.iirSampleBR * (1_f64 - iirAmountB)) + (inputSampleR * iirAmountB));
            inputSampleR -= self.iirSampleBR;
            if (outPad != 1_f64) {
                inputSampleL *= outPad;
                inputSampleR *= outPad;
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
