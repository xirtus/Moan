// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows ZNotch2: port of `libs/airwindows/src/{ZNotch2.h, ZNotch2.cpp, ZNotch2Proc.cpp}` as shipped in Surge XT.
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

pub struct ZNotch2 {
    pub base: AwBase,
    iirSampleAL: f64,
    iirSampleAR: f64,
    biquadA: [f64; 21],
    biquadB: [f64; 21],
    biquadC: [f64; 21],
    biquadD: [f64; 21],
    inTrimA: f64,
    inTrimB: f64,
    outTrimA: f64,
    outTrimB: f64,
    wetA: f64,
    wetB: f64,
    fixA: [f64; 11],
    fixB: [f64; 11],
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl ZNotch2 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(ZNotch2 {
            base: AwBase::new(4),
            iirSampleAL: 0.0,
            iirSampleAR: 0.0,
            biquadA: [0.0; 21],
            biquadB: [0.0; 21],
            biquadC: [0.0; 21],
            biquadD: [0.0; 21],
            inTrimA: 0.0,
            inTrimB: 0.0,
            outTrimA: 0.0,
            outTrimB: 0.0,
            wetA: 0.0,
            wetB: 0.0,
            fixA: [0.0; 11],
            fixB: [0.0; 11],
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.10000000000000001_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((1_f64) as f32);
        self.D = ((0.5_f64) as f32);
        self.iirSampleAL = 0_f64;
        self.iirSampleAR = 0_f64;
        {
            let mut x: i32 = 0;
            while (x < 21) {
                self.biquadA[(x) as usize] = 0_f64;
                self.biquadB[(x) as usize] = 0_f64;
                self.biquadC[(x) as usize] = 0_f64;
                self.biquadD[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
            }
        }
        self.inTrimA = 0.10000000000000001_f64;
        self.inTrimB = 0.10000000000000001_f64;
        self.outTrimA = 1_f64;
        self.outTrimB = 1_f64;
        self.wetA = 0.5_f64;
        self.wetB = 0.5_f64;
        {
            let mut x: i32 = 0;
            while (x < 11) {
                self.fixA[(x) as usize] = 0_f64;
                self.fixB[(x) as usize] = 0_f64;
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

impl AirWin for ZNotch2 {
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
                    vst_strncpy(text, "Input");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Cutoff");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Poles");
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
                2 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.C }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                3 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.D }) as f64) * 100_f64) as f32),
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
        let mut inFramesToProcess: i32 = sampleFrames;
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        self.biquadA[0] = (((pow(((self.B) as f64), ((3) as f64)) * 4700_f64) / self.base.sr)
            + 9.9630000000000009E-4_f64);
        let mut clipFactor: f64 =
            (0.91000000000000003_f64 - ((1_f64 - ((self.B) as f64)) * 0.14999999999999999_f64));
        self.biquadA[1] = 0.6180339887498949_f64;
        self.biquadA[7] = self.biquadA[12];
        self.biquadA[8] = self.biquadA[13];
        self.biquadA[9] = self.biquadA[14];
        self.biquadA[10] = self.biquadA[15];
        self.biquadA[11] = self.biquadA[16];
        let mut K: f64 = tan((3.1415926535897931_f64 * self.biquadA[0]));
        let mut norm: f64 = (1_f64 / ((1_f64 + (K / self.biquadA[1])) + (K * K)));
        self.biquadA[12] = ((1_f64 + (K * K)) * norm);
        self.biquadA[13] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.biquadA[14] = self.biquadA[12];
        self.biquadA[15] = self.biquadA[13];
        self.biquadA[16] = (((1_f64 - (K / self.biquadA[1])) + (K * K)) * norm);
        self.inTrimA = self.inTrimB;
        self.inTrimB = (((self.A) as f64) * 10_f64);
        self.inTrimB *= self.inTrimB;
        self.inTrimB *= self.inTrimB;
        self.outTrimA = self.outTrimB;
        self.outTrimB = (((self.C) as f64) * 10_f64);
        self.wetA = self.wetB;
        self.wetB = pow(((self.D) as f64), ((2) as f64));
        let mut iirAmountA: f64 = (6.8999999999999997E-4_f64 / overallscale);
        self.fixA[0] = {
            let __t = (15500_f64 / self.base.sr);
            self.fixB[0] = __t;
            __t
        };
        self.fixA[1] = {
            let __t = 0.93500000000000005_f64;
            self.fixB[1] = __t;
            __t
        };
        K = tan((3.1415926535897931_f64 * self.fixB[0]));
        norm = (1_f64 / ((1_f64 + (K / self.fixB[1])) + (K * K)));
        self.fixA[2] = {
            let __t = ((K * K) * norm);
            self.fixB[2] = __t;
            __t
        };
        self.fixA[3] = {
            let __t = (2_f64 * self.fixB[2]);
            self.fixB[3] = __t;
            __t
        };
        self.fixA[4] = {
            let __t = self.fixB[2];
            self.fixB[4] = __t;
            __t
        };
        self.fixA[5] = {
            let __t = ((2_f64 * ((K * K) - 1_f64)) * norm);
            self.fixB[5] = __t;
            __t
        };
        self.fixA[6] = {
            let __t = (((1_f64 - (K / self.fixB[1])) + (K * K)) * norm);
            self.fixB[6] = __t;
            __t
        };
        let mut trim: f64 = (0.10000000000000001_f64 + (3.7120000000000002_f64 * self.biquadA[0]));
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            if (fabs(inputSampleL) < 1.18E-23_f64) {
                inputSampleL = (((self.fpdL) as f64) * 1.18E-17_f64);
            }
            if (fabs(inputSampleR) < 1.18E-23_f64) {
                inputSampleR = (((self.fpdR) as f64) * 1.18E-17_f64);
            }
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            let mut overallDrySampleL: f64 = inputSampleL;
            let mut overallDrySampleR: f64 = inputSampleR;
            let mut outSample: f64 = (((sampleFrames) as f64) / ((inFramesToProcess) as f64));
            self.biquadA[2] =
                ((self.biquadA[7] * outSample) + (self.biquadA[12] * (1_f64 - outSample)));
            self.biquadA[3] =
                ((self.biquadA[8] * outSample) + (self.biquadA[13] * (1_f64 - outSample)));
            self.biquadA[4] =
                ((self.biquadA[9] * outSample) + (self.biquadA[14] * (1_f64 - outSample)));
            self.biquadA[5] =
                ((self.biquadA[10] * outSample) + (self.biquadA[15] * (1_f64 - outSample)));
            self.biquadA[6] =
                ((self.biquadA[11] * outSample) + (self.biquadA[16] * (1_f64 - outSample)));
            {
                let mut x: i32 = 0;
                while (x < 7) {
                    self.biquadD[(x) as usize] = {
                        let __t = {
                            let __t = self.biquadA[(x) as usize];
                            self.biquadB[(x) as usize] = __t;
                            __t
                        };
                        self.biquadC[(x) as usize] = __t;
                        __t
                    };
                    x = x.wrapping_add(1);
                }
            }
            let mut inTrim: f64 =
                ((self.inTrimA * outSample) + (self.inTrimB * (1_f64 - outSample)));
            let mut outTrim: f64 =
                ((self.outTrimA * outSample) + (self.outTrimB * (1_f64 - outSample)));
            let mut wet: f64 = ((self.wetA * outSample) + (self.wetB * (1_f64 - outSample)));
            let mut aWet: f64 = 1_f64;
            let mut bWet: f64 = 1_f64;
            let mut cWet: f64 = 1_f64;
            let mut dWet: f64 = (wet * 4_f64);
            if (dWet < 1_f64) {
                aWet = dWet;
                bWet = 0_f64;
                cWet = 0_f64;
                dWet = 0_f64;
            } else if (dWet < 2_f64) {
                bWet = (dWet - 1_f64);
                cWet = 0_f64;
                dWet = 0_f64;
            } else if (dWet < 3_f64) {
                cWet = (dWet - 2_f64);
                dWet = 0_f64;
            } else {
                dWet -= 3_f64;
            }
            if (inTrim != 1_f64) {
                inputSampleL *= inTrim;
                inputSampleR *= inTrim;
            }
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            }
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            }
            inputSampleL *= trim;
            inputSampleR *= trim;
            inputSampleL /= clipFactor;
            inputSampleR /= clipFactor;
            outSample = ((inputSampleL * self.biquadA[2]) + self.biquadA[17]);
            if (outSample > 1_f64) {
                outSample = 1_f64;
            }
            if (outSample < (-1_f64)) {
                outSample = (-1_f64);
            }
            self.biquadA[17] = (((inputSampleL * self.biquadA[3]) - (outSample * self.biquadA[5]))
                + self.biquadA[18]);
            self.biquadA[18] = ((inputSampleL * self.biquadA[4]) - (outSample * self.biquadA[6]));
            drySampleL = {
                let __t = outSample;
                inputSampleL = __t;
                __t
            };
            outSample = ((inputSampleR * self.biquadA[2]) + self.biquadA[19]);
            if (outSample > 1_f64) {
                outSample = 1_f64;
            }
            if (outSample < (-1_f64)) {
                outSample = (-1_f64);
            }
            self.biquadA[19] = (((inputSampleR * self.biquadA[3]) - (outSample * self.biquadA[5]))
                + self.biquadA[20]);
            self.biquadA[20] = ((inputSampleR * self.biquadA[4]) - (outSample * self.biquadA[6]));
            drySampleR = {
                let __t = outSample;
                inputSampleR = __t;
                __t
            };
            if (bWet > 0_f64) {
                inputSampleL /= clipFactor;
                outSample = ((inputSampleL * self.biquadB[2]) + self.biquadB[17]);
                if (outSample > 1_f64) {
                    outSample = 1_f64;
                }
                if (outSample < (-1_f64)) {
                    outSample = (-1_f64);
                }
                self.biquadB[17] = (((inputSampleL * self.biquadB[3])
                    - (outSample * self.biquadB[5]))
                    + self.biquadB[18]);
                self.biquadB[18] =
                    ((inputSampleL * self.biquadB[4]) - (outSample * self.biquadB[6]));
                drySampleL = {
                    let __t = ((outSample * bWet) + (drySampleL * (1_f64 - bWet)));
                    inputSampleL = __t;
                    __t
                };
                inputSampleR /= clipFactor;
                outSample = ((inputSampleR * self.biquadB[2]) + self.biquadB[19]);
                if (outSample > 1_f64) {
                    outSample = 1_f64;
                }
                if (outSample < (-1_f64)) {
                    outSample = (-1_f64);
                }
                self.biquadB[19] = (((inputSampleR * self.biquadB[3])
                    - (outSample * self.biquadB[5]))
                    + self.biquadB[20]);
                self.biquadB[20] =
                    ((inputSampleR * self.biquadB[4]) - (outSample * self.biquadB[6]));
                drySampleR = {
                    let __t = ((outSample * bWet) + (drySampleR * (1_f64 - bWet)));
                    inputSampleR = __t;
                    __t
                };
            }
            if (cWet > 0_f64) {
                inputSampleL /= clipFactor;
                outSample = ((inputSampleL * self.biquadC[2]) + self.biquadC[17]);
                if (outSample > 1_f64) {
                    outSample = 1_f64;
                }
                if (outSample < (-1_f64)) {
                    outSample = (-1_f64);
                }
                self.biquadC[17] = (((inputSampleL * self.biquadC[3])
                    - (outSample * self.biquadC[5]))
                    + self.biquadC[18]);
                self.biquadC[18] =
                    ((inputSampleL * self.biquadC[4]) - (outSample * self.biquadC[6]));
                drySampleL = {
                    let __t = ((outSample * cWet) + (drySampleL * (1_f64 - cWet)));
                    inputSampleL = __t;
                    __t
                };
                inputSampleR /= clipFactor;
                outSample = ((inputSampleR * self.biquadC[2]) + self.biquadC[19]);
                if (outSample > 1_f64) {
                    outSample = 1_f64;
                }
                if (outSample < (-1_f64)) {
                    outSample = (-1_f64);
                }
                self.biquadC[19] = (((inputSampleR * self.biquadC[3])
                    - (outSample * self.biquadC[5]))
                    + self.biquadC[20]);
                self.biquadC[20] =
                    ((inputSampleR * self.biquadC[4]) - (outSample * self.biquadC[6]));
                drySampleR = {
                    let __t = ((outSample * cWet) + (drySampleR * (1_f64 - cWet)));
                    inputSampleR = __t;
                    __t
                };
            }
            if (dWet > 0_f64) {
                inputSampleL /= clipFactor;
                outSample = ((inputSampleL * self.biquadD[2]) + self.biquadD[17]);
                if (outSample > 1_f64) {
                    outSample = 1_f64;
                }
                if (outSample < (-1_f64)) {
                    outSample = (-1_f64);
                }
                self.biquadD[17] = (((inputSampleL * self.biquadD[3])
                    - (outSample * self.biquadD[5]))
                    + self.biquadD[18]);
                self.biquadD[18] =
                    ((inputSampleL * self.biquadD[4]) - (outSample * self.biquadD[6]));
                drySampleL = {
                    let __t = ((outSample * dWet) + (drySampleL * (1_f64 - dWet)));
                    inputSampleL = __t;
                    __t
                };
                inputSampleR /= clipFactor;
                outSample = ((inputSampleR * self.biquadD[2]) + self.biquadD[19]);
                if (outSample > 1_f64) {
                    outSample = 1_f64;
                }
                if (outSample < (-1_f64)) {
                    outSample = (-1_f64);
                }
                self.biquadD[19] = (((inputSampleR * self.biquadD[3])
                    - (outSample * self.biquadD[5]))
                    + self.biquadD[20]);
                self.biquadD[20] =
                    ((inputSampleR * self.biquadD[4]) - (outSample * self.biquadD[6]));
                drySampleR = {
                    let __t = ((outSample * dWet) + (drySampleR * (1_f64 - dWet)));
                    inputSampleR = __t;
                    __t
                };
            }
            inputSampleL /= clipFactor;
            inputSampleR /= clipFactor;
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
            outSample = ((inputSampleL * self.fixA[2]) + self.fixA[7]);
            self.fixA[7] =
                (((inputSampleL * self.fixA[3]) - (outSample * self.fixA[5])) + self.fixA[8]);
            self.fixA[8] = ((inputSampleL * self.fixA[4]) - (outSample * self.fixA[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixA[2]) + self.fixA[9]);
            self.fixA[9] =
                (((inputSampleR * self.fixA[3]) - (outSample * self.fixA[5])) + self.fixA[10]);
            self.fixA[10] = ((inputSampleR * self.fixA[4]) - (outSample * self.fixA[6]));
            inputSampleR = outSample;
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            }
            inputSampleL -= (((((inputSampleL * inputSampleL) * inputSampleL) * inputSampleL)
                * inputSampleL)
                * 0.17680000000000001_f64);
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            }
            inputSampleR -= (((((inputSampleR * inputSampleR) * inputSampleR) * inputSampleR)
                * inputSampleR)
                * 0.17680000000000001_f64);
            outSample = ((inputSampleL * self.fixB[2]) + self.fixB[7]);
            self.fixB[7] =
                (((inputSampleL * self.fixB[3]) - (outSample * self.fixB[5])) + self.fixB[8]);
            self.fixB[8] = ((inputSampleL * self.fixB[4]) - (outSample * self.fixB[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixB[2]) + self.fixB[9]);
            self.fixB[9] =
                (((inputSampleR * self.fixB[3]) - (outSample * self.fixB[5])) + self.fixB[10]);
            self.fixB[10] = ((inputSampleR * self.fixB[4]) - (outSample * self.fixB[6]));
            inputSampleR = outSample;
            if (outTrim != 1_f64) {
                inputSampleL *= outTrim;
                inputSampleR *= outTrim;
            }
            if (aWet != 1_f64) {
                inputSampleL = ((inputSampleL * aWet) + (overallDrySampleL * (1_f64 - aWet)));
                inputSampleR = ((inputSampleR * aWet) + (overallDrySampleR * (1_f64 - aWet)));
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
