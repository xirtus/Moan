// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows MackEQ: port of `libs/airwindows/src/{MackEQ.h, MackEQ.cpp, MackEQProc.cpp}` as shipped in Surge XT.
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

pub struct MackEQ {
    pub base: AwBase,
    iirSampleAL: f64,
    iirSampleBL: f64,
    iirSampleCL: f64,
    iirSampleDL: f64,
    iirSampleEL: f64,
    iirSampleFL: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    iirSampleCR: f64,
    iirSampleDR: f64,
    iirSampleER: f64,
    iirSampleFR: f64,
    biquadA: [f64; 15],
    biquadB: [f64; 15],
    biquadC: [f64; 15],
    biquadD: [f64; 15],
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl MackEQ {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(MackEQ {
            base: AwBase::new(5),
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            iirSampleCL: 0.0,
            iirSampleDL: 0.0,
            iirSampleEL: 0.0,
            iirSampleFL: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            iirSampleCR: 0.0,
            iirSampleDR: 0.0,
            iirSampleER: 0.0,
            iirSampleFR: 0.0,
            biquadA: [0.0; 15],
            biquadB: [0.0; 15],
            biquadC: [0.0; 15],
            biquadD: [0.0; 15],
            fpdL: 0,
            fpdR: 0,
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
        self.A = ((0.10000000000000001_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((1_f64) as f32);
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.iirSampleCL = 0_f64;
        self.iirSampleDL = 0_f64;
        self.iirSampleEL = 0_f64;
        self.iirSampleFL = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.iirSampleCR = 0_f64;
        self.iirSampleDR = 0_f64;
        self.iirSampleER = 0_f64;
        self.iirSampleFR = 0_f64;
        {
            let mut x: i32 = 0;
            while (x < 15) {
                self.biquadA[(x) as usize] = 0_f64;
                self.biquadB[(x) as usize] = 0_f64;
                self.biquadC[(x) as usize] = 0_f64;
                self.biquadD[(x) as usize] = 0_f64;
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

impl AirWin for MackEQ {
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
                    vst_strncpy(text, "Trim");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Hi");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Lo");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Gain");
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
                2 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.C }) * ((100) as f32)),
                        text,
                    );
                    break 'sw1;
                }
                3 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.D }) * ((100) as f32)),
                        text,
                    );
                    break 'sw1;
                }
                4 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.E }) * ((100) as f32)),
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
                2 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "%");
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
        inTrim *= inTrim;
        let mut gainHigh: f64 = (pow(((self.B) as f64), ((2) as f64)) * 4_f64);
        let mut outHigh: f64 = ((sqrtf(self.B)) as f64);
        let mut gainBass: f64 = (pow(((self.C) as f64), ((2) as f64)) * 4_f64);
        let mut outBass: f64 = ((sqrtf(self.C)) as f64);
        let mut outPad: f64 = ((self.D) as f64);
        let mut wet: f64 = ((self.E) as f64);
        let mut iirAmountA: f64 = (0.001860867_f64 / overallscale);
        let mut iirAmountB: f64 = (2.8749599999999999E-4_f64 / overallscale);
        let mut iirBassMid: f64 = (0.159_f64 / overallscale);
        let mut iirMidHigh: f64 = (0.23599999999999999_f64 / overallscale);
        self.biquadD[0] = {
            let __t = {
                let __t = {
                    let __t = (19160_f64 / self.base.sr);
                    self.biquadA[0] = __t;
                    __t
                };
                self.biquadB[0] = __t;
                __t
            };
            self.biquadC[0] = __t;
            __t
        };
        self.biquadA[1] = 0.43168498168498198_f64;
        self.biquadB[1] = 1.1582298_f64;
        self.biquadC[1] = 0.65702738275126904_f64;
        self.biquadD[1] = 1.076210852946577_f64;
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
        K = tan((3.1415926535897931_f64 * self.biquadC[0]));
        norm = (1_f64 / ((1_f64 + (K / self.biquadC[1])) + (K * K)));
        self.biquadC[2] = ((K * K) * norm);
        self.biquadC[3] = (2_f64 * self.biquadC[2]);
        self.biquadC[4] = self.biquadC[2];
        self.biquadC[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.biquadC[6] = (((1_f64 - (K / self.biquadC[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.biquadD[0]));
        norm = (1_f64 / ((1_f64 + (K / self.biquadD[1])) + (K * K)));
        self.biquadD[2] = ((K * K) * norm);
        self.biquadD[3] = (2_f64 * self.biquadD[2]);
        self.biquadD[4] = self.biquadD[2];
        self.biquadD[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.biquadD[6] = (((1_f64 - (K / self.biquadD[1])) + (K * K)) * norm);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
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
            if (fabs(self.iirSampleCL) < 1.18E-37_f64) {
                self.iirSampleCL = 0_f64;
            }
            self.iirSampleCL =
                ((self.iirSampleCL * (1_f64 - iirBassMid)) + (inputSampleL * iirBassMid));
            if (fabs(self.iirSampleCR) < 1.18E-37_f64) {
                self.iirSampleCR = 0_f64;
            }
            self.iirSampleCR =
                ((self.iirSampleCR * (1_f64 - iirBassMid)) + (inputSampleR * iirBassMid));
            let mut bassSampleL: f64 = self.iirSampleCL;
            let mut midSampleL: f64 = (inputSampleL - bassSampleL);
            let mut bassSampleR: f64 = self.iirSampleCR;
            let mut midSampleR: f64 = (inputSampleR - bassSampleR);
            if (gainBass != 1_f64) {
                bassSampleL *= gainBass;
                bassSampleR *= gainBass;
            }
            if (bassSampleL > 1_f64) {
                bassSampleL = 1_f64;
            }
            if (bassSampleL < (-1_f64)) {
                bassSampleL = (-1_f64);
            }
            bassSampleL -= (pow(bassSampleL, ((5) as f64)) * 0.17680000000000001_f64);
            if (bassSampleR > 1_f64) {
                bassSampleR = 1_f64;
            }
            if (bassSampleR < (-1_f64)) {
                bassSampleR = (-1_f64);
            }
            bassSampleR -= (pow(bassSampleR, ((5) as f64)) * 0.17680000000000001_f64);
            if (fabs(self.iirSampleDL) < 1.18E-37_f64) {
                self.iirSampleDL = 0_f64;
            }
            self.iirSampleDL =
                ((self.iirSampleDL * (1_f64 - iirBassMid)) + (bassSampleL * iirBassMid));
            bassSampleL = self.iirSampleDL;
            if (fabs(self.iirSampleDR) < 1.18E-37_f64) {
                self.iirSampleDR = 0_f64;
            }
            self.iirSampleDR =
                ((self.iirSampleDR * (1_f64 - iirBassMid)) + (bassSampleR * iirBassMid));
            bassSampleR = self.iirSampleDR;
            if (fabs(self.iirSampleEL) < 1.18E-37_f64) {
                self.iirSampleEL = 0_f64;
            }
            self.iirSampleEL =
                ((self.iirSampleEL * (1_f64 - iirMidHigh)) + (midSampleL * iirMidHigh));
            let mut highSampleL: f64 = (midSampleL - self.iirSampleEL);
            midSampleL = self.iirSampleEL;
            if (fabs(self.iirSampleER) < 1.18E-37_f64) {
                self.iirSampleER = 0_f64;
            }
            self.iirSampleER =
                ((self.iirSampleER * (1_f64 - iirMidHigh)) + (midSampleR * iirMidHigh));
            let mut highSampleR: f64 = (midSampleR - self.iirSampleER);
            midSampleR = self.iirSampleER;
            if (fabs(self.iirSampleFL) < 1.18E-37_f64) {
                self.iirSampleFL = 0_f64;
            }
            self.iirSampleFL =
                ((self.iirSampleFL * (1_f64 - iirMidHigh)) + (highSampleL * iirMidHigh));
            highSampleL -= self.iirSampleFL;
            if (fabs(self.iirSampleFR) < 1.18E-37_f64) {
                self.iirSampleFR = 0_f64;
            }
            self.iirSampleFR =
                ((self.iirSampleFR * (1_f64 - iirMidHigh)) + (highSampleR * iirMidHigh));
            highSampleR -= self.iirSampleFR;
            if (gainHigh != 1_f64) {
                highSampleL *= gainHigh;
                highSampleR *= gainHigh;
            }
            if (highSampleL > 1_f64) {
                highSampleL = 1_f64;
            }
            if (highSampleL < (-1_f64)) {
                highSampleL = (-1_f64);
            }
            highSampleL -= (pow(highSampleL, ((5) as f64)) * 0.17680000000000001_f64);
            if (highSampleR > 1_f64) {
                highSampleR = 1_f64;
            }
            if (highSampleR < (-1_f64)) {
                highSampleR = (-1_f64);
            }
            highSampleR -= (pow(highSampleR, ((5) as f64)) * 0.17680000000000001_f64);
            inputSampleL =
                ((((bassSampleL * outBass) + midSampleL) + (highSampleL * outHigh)) * 4_f64);
            inputSampleR =
                ((((bassSampleR * outBass) + midSampleR) + (highSampleR * outHigh)) * 4_f64);
            outSampleL = (((((self.biquadC[2] * inputSampleL)
                + (self.biquadC[3] * self.biquadC[7]))
                + (self.biquadC[4] * self.biquadC[8]))
                - (self.biquadC[5] * self.biquadC[9]))
                - (self.biquadC[6] * self.biquadC[10]));
            self.biquadC[8] = self.biquadC[7];
            self.biquadC[7] = inputSampleL;
            inputSampleL = outSampleL;
            self.biquadC[10] = self.biquadC[9];
            self.biquadC[9] = inputSampleL;
            outSampleR = (((((self.biquadC[2] * inputSampleR)
                + (self.biquadC[3] * self.biquadC[11]))
                + (self.biquadC[4] * self.biquadC[12]))
                - (self.biquadC[5] * self.biquadC[13]))
                - (self.biquadC[6] * self.biquadC[14]));
            self.biquadC[12] = self.biquadC[11];
            self.biquadC[11] = inputSampleR;
            inputSampleR = outSampleR;
            self.biquadC[14] = self.biquadC[13];
            self.biquadC[13] = inputSampleR;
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
            outSampleL = (((((self.biquadD[2] * inputSampleL)
                + (self.biquadD[3] * self.biquadD[7]))
                + (self.biquadD[4] * self.biquadD[8]))
                - (self.biquadD[5] * self.biquadD[9]))
                - (self.biquadD[6] * self.biquadD[10]));
            self.biquadD[8] = self.biquadD[7];
            self.biquadD[7] = inputSampleL;
            inputSampleL = outSampleL;
            self.biquadD[10] = self.biquadD[9];
            self.biquadD[9] = inputSampleL;
            outSampleR = (((((self.biquadD[2] * inputSampleR)
                + (self.biquadD[3] * self.biquadD[11]))
                + (self.biquadD[4] * self.biquadD[12]))
                - (self.biquadD[5] * self.biquadD[13]))
                - (self.biquadD[6] * self.biquadD[14]));
            self.biquadD[12] = self.biquadD[11];
            self.biquadD[11] = inputSampleR;
            inputSampleR = outSampleR;
            self.biquadD[14] = self.biquadD[13];
            self.biquadD[13] = inputSampleR;
            if (outPad != 1_f64) {
                inputSampleL *= outPad;
                inputSampleR *= outPad;
            }
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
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
