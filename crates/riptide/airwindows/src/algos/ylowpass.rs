// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows YLowpass: port of `libs/airwindows/src/{YLowpass.h, YLowpass.cpp, YLowpassProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 6;

pub struct YLowpass {
    pub base: AwBase,
    biquad: [f64; 21],
    powFactorA: f64,
    powFactorB: f64,
    inTrimA: f64,
    inTrimB: f64,
    outTrimA: f64,
    outTrimB: f64,
    fixA: [f64; 11],
    fixB: [f64; 11],
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
}

impl YLowpass {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(YLowpass {
            base: AwBase::new(6),
            biquad: [0.0; 21],
            powFactorA: 0.0,
            powFactorB: 0.0,
            inTrimA: 0.0,
            inTrimB: 0.0,
            outTrimA: 0.0,
            outTrimB: 0.0,
            fixA: [0.0; 11],
            fixB: [0.0; 11],
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
            F: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.10000000000000001_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.10000000000000001_f64) as f32);
        self.D = ((0.10000000000000001_f64) as f32);
        self.E = ((1_f64) as f32);
        self.F = ((1_f64) as f32);
        {
            let mut x: i32 = 0;
            while (x < 21) {
                self.biquad[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
            }
        }
        self.powFactorA = 1_f64;
        self.powFactorB = 1_f64;
        self.inTrimA = 0.10000000000000001_f64;
        self.inTrimB = 0.10000000000000001_f64;
        self.outTrimA = 1_f64;
        self.outTrimB = 1_f64;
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

impl AirWin for YLowpass {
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
                5 => {
                    self.F = value;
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
                5 => {
                    return self.F;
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
                    vst_strncpy(text, "Gain");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Cutoff");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Resonance");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Edge");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                5 => {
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
                4 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.E }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                5 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.F }) as f64) * 100_f64) as f32),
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
        self.inTrimA = self.inTrimB;
        self.inTrimB = (((self.A) as f64) * 10_f64);
        self.biquad[0] = (pow(((self.B) as f64), ((3) as f64)) * 2.0E+4_f64);
        if (self.biquad[0] < 15_f64) {
            self.biquad[0] = 15_f64;
        }
        self.biquad[0] /= self.base.sr;
        self.biquad[1] =
            ((pow(((self.C) as f64), ((2) as f64)) * 15_f64) + 0.55710000000000004_f64);
        self.biquad[7] = self.biquad[12];
        self.biquad[8] = self.biquad[13];
        self.biquad[9] = self.biquad[14];
        self.biquad[10] = self.biquad[15];
        self.biquad[11] = self.biquad[16];
        let mut K: f64 = tan((3.1415926535897931_f64 * self.biquad[0]));
        let mut norm: f64 = (1_f64 / ((1_f64 + (K / self.biquad[1])) + (K * K)));
        self.biquad[12] = ((K * K) * norm);
        self.biquad[13] = (2_f64 * self.biquad[12]);
        self.biquad[14] = self.biquad[12];
        self.biquad[15] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.biquad[16] = (((1_f64 - (K / self.biquad[1])) + (K * K)) * norm);
        self.powFactorA = self.powFactorB;
        self.powFactorB = pow((((self.D) as f64) + 0.90000000000000002_f64), ((4) as f64));
        self.outTrimA = self.outTrimB;
        self.outTrimB = ((self.E) as f64);
        let mut wet: f64 = ((self.F) as f64);
        self.fixA[0] = {
            let __t = (2.0E+4_f64 / self.base.sr);
            self.fixB[0] = __t;
            __t
        };
        self.fixA[1] = {
            let __t = 0.70709999999999995_f64;
            self.fixB[1] = __t;
            __t
        };
        K = tan((3.1415926535897931_f64 * self.fixA[0]));
        norm = (1_f64 / ((1_f64 + (K / self.fixA[1])) + (K * K)));
        self.fixA[2] = {
            let __t = ((K * K) * norm);
            self.fixB[2] = __t;
            __t
        };
        self.fixA[3] = {
            let __t = (2_f64 * self.fixA[2]);
            self.fixB[3] = __t;
            __t
        };
        self.fixA[4] = {
            let __t = self.fixA[2];
            self.fixB[4] = __t;
            __t
        };
        self.fixA[5] = {
            let __t = ((2_f64 * ((K * K) - 1_f64)) * norm);
            self.fixB[5] = __t;
            __t
        };
        self.fixA[6] = {
            let __t = (((1_f64 - (K / self.fixA[1])) + (K * K)) * norm);
            self.fixB[6] = __t;
            __t
        };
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
            let mut temp: f64 = (((sampleFrames) as f64) / ((inFramesToProcess) as f64));
            self.biquad[2] = ((self.biquad[7] * temp) + (self.biquad[12] * (1_f64 - temp)));
            self.biquad[3] = ((self.biquad[8] * temp) + (self.biquad[13] * (1_f64 - temp)));
            self.biquad[4] = ((self.biquad[9] * temp) + (self.biquad[14] * (1_f64 - temp)));
            self.biquad[5] = ((self.biquad[10] * temp) + (self.biquad[15] * (1_f64 - temp)));
            self.biquad[6] = ((self.biquad[11] * temp) + (self.biquad[16] * (1_f64 - temp)));
            let mut powFactor: f64 =
                ((self.powFactorA * temp) + (self.powFactorB * (1_f64 - temp)));
            let mut inTrim: f64 = ((self.inTrimA * temp) + (self.inTrimB * (1_f64 - temp)));
            let mut outTrim: f64 = ((self.outTrimA * temp) + (self.outTrimB * (1_f64 - temp)));
            inputSampleL *= inTrim;
            inputSampleR *= inTrim;
            temp = ((inputSampleL * self.fixA[2]) + self.fixA[7]);
            self.fixA[7] = (((inputSampleL * self.fixA[3]) - (temp * self.fixA[5])) + self.fixA[8]);
            self.fixA[8] = ((inputSampleL * self.fixA[4]) - (temp * self.fixA[6]));
            inputSampleL = temp;
            temp = ((inputSampleR * self.fixA[2]) + self.fixA[9]);
            self.fixA[9] =
                (((inputSampleR * self.fixA[3]) - (temp * self.fixA[5])) + self.fixA[10]);
            self.fixA[10] = ((inputSampleR * self.fixA[4]) - (temp * self.fixA[6]));
            inputSampleR = temp;
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            } else if (inputSampleL > 0_f64) {
                inputSampleL = (1_f64 - pow((1_f64 - inputSampleL), powFactor));
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            } else if (inputSampleL < 0_f64) {
                inputSampleL = ((-1_f64) + pow((1_f64 + inputSampleL), powFactor));
            }
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            } else if (inputSampleR > 0_f64) {
                inputSampleR = (1_f64 - pow((1_f64 - inputSampleR), powFactor));
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            } else if (inputSampleR < 0_f64) {
                inputSampleR = ((-1_f64) + pow((1_f64 + inputSampleR), powFactor));
            }
            temp = ((inputSampleL * self.biquad[2]) + self.biquad[17]);
            self.biquad[17] =
                (((inputSampleL * self.biquad[3]) - (temp * self.biquad[5])) + self.biquad[18]);
            self.biquad[18] = ((inputSampleL * self.biquad[4]) - (temp * self.biquad[6]));
            inputSampleL = temp;
            temp = ((inputSampleR * self.biquad[2]) + self.biquad[19]);
            self.biquad[19] =
                (((inputSampleR * self.biquad[3]) - (temp * self.biquad[5])) + self.biquad[20]);
            self.biquad[20] = ((inputSampleR * self.biquad[4]) - (temp * self.biquad[6]));
            inputSampleR = temp;
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            } else if (inputSampleL > 0_f64) {
                inputSampleL = (1_f64 - pow((1_f64 - inputSampleL), (1_f64 / powFactor)));
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            } else if (inputSampleL < 0_f64) {
                inputSampleL = ((-1_f64) + pow((1_f64 + inputSampleL), (1_f64 / powFactor)));
            }
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            } else if (inputSampleR > 0_f64) {
                inputSampleR = (1_f64 - pow((1_f64 - inputSampleR), (1_f64 / powFactor)));
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            } else if (inputSampleR < 0_f64) {
                inputSampleR = ((-1_f64) + pow((1_f64 + inputSampleR), (1_f64 / powFactor)));
            }
            inputSampleL *= outTrim;
            inputSampleR *= outTrim;
            temp = ((inputSampleL * self.fixB[2]) + self.fixB[7]);
            self.fixB[7] = (((inputSampleL * self.fixB[3]) - (temp * self.fixB[5])) + self.fixB[8]);
            self.fixB[8] = ((inputSampleL * self.fixB[4]) - (temp * self.fixB[6]));
            inputSampleL = temp;
            temp = ((inputSampleR * self.fixB[2]) + self.fixB[9]);
            self.fixB[9] =
                (((inputSampleR * self.fixB[3]) - (temp * self.fixB[5])) + self.fixB[10]);
            self.fixB[10] = ((inputSampleR * self.fixB[4]) - (temp * self.fixB[6]));
            inputSampleR = temp;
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
