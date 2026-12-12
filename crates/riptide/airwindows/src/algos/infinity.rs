// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Infinity: port of `libs/airwindows/src/{Infinity.h, Infinity.cpp, InfinityProc.cpp}` as shipped in Surge XT.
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

pub struct Infinity {
    pub base: AwBase,
    biquadA: [f64; 11],
    biquadB: [f64; 11],
    biquadC: [f64; 11],
    aAL: Vec<f64>,
    aBL: Vec<f64>,
    aCL: Vec<f64>,
    aDL: Vec<f64>,
    aEL: Vec<f64>,
    aFL: Vec<f64>,
    aGL: Vec<f64>,
    aHL: Vec<f64>,
    aIL: Vec<f64>,
    aJL: Vec<f64>,
    aKL: Vec<f64>,
    aLL: Vec<f64>,
    aML: Vec<f64>,
    aAR: Vec<f64>,
    aBR: Vec<f64>,
    aCR: Vec<f64>,
    aDR: Vec<f64>,
    aER: Vec<f64>,
    aFR: Vec<f64>,
    aGR: Vec<f64>,
    aHR: Vec<f64>,
    aIR: Vec<f64>,
    aJR: Vec<f64>,
    aKR: Vec<f64>,
    aLR: Vec<f64>,
    aMR: Vec<f64>,
    countA: i32,
    delayA: i32,
    countB: i32,
    delayB: i32,
    countC: i32,
    delayC: i32,
    countD: i32,
    delayD: i32,
    countE: i32,
    delayE: i32,
    countF: i32,
    delayF: i32,
    countG: i32,
    delayG: i32,
    countH: i32,
    delayH: i32,
    countI: i32,
    delayI: i32,
    countJ: i32,
    delayJ: i32,
    countK: i32,
    delayK: i32,
    countL: i32,
    delayL: i32,
    countM: i32,
    delayM: i32,
    feedbackAL: f64,
    feedbackBL: f64,
    feedbackCL: f64,
    feedbackDL: f64,
    feedbackEL: f64,
    feedbackFL: f64,
    feedbackGL: f64,
    feedbackHL: f64,
    feedbackAR: f64,
    feedbackBR: f64,
    feedbackCR: f64,
    feedbackDR: f64,
    feedbackER: f64,
    feedbackFR: f64,
    feedbackGR: f64,
    feedbackHR: f64,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
    G: f32,
    clearState: bool,
    tailFadeOutLen: i32,
    tailFadeOutCounter: i32,
}

impl Infinity {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Infinity {
            base: AwBase::new(5),
            biquadA: [0.0; 11],
            biquadB: [0.0; 11],
            biquadC: [0.0; 11],
            aAL: vec![0.0; 8111],
            aBL: vec![0.0; 7511],
            aCL: vec![0.0; 7311],
            aDL: vec![0.0; 6911],
            aEL: vec![0.0; 6311],
            aFL: vec![0.0; 6111],
            aGL: vec![0.0; 5511],
            aHL: vec![0.0; 4911],
            aIL: vec![0.0; 4511],
            aJL: vec![0.0; 4311],
            aKL: vec![0.0; 3911],
            aLL: vec![0.0; 3311],
            aML: vec![0.0; 3111],
            aAR: vec![0.0; 8111],
            aBR: vec![0.0; 7511],
            aCR: vec![0.0; 7311],
            aDR: vec![0.0; 6911],
            aER: vec![0.0; 6311],
            aFR: vec![0.0; 6111],
            aGR: vec![0.0; 5511],
            aHR: vec![0.0; 4911],
            aIR: vec![0.0; 4511],
            aJR: vec![0.0; 4311],
            aKR: vec![0.0; 3911],
            aLR: vec![0.0; 3311],
            aMR: vec![0.0; 3111],
            countA: 0,
            delayA: 0,
            countB: 0,
            delayB: 0,
            countC: 0,
            delayC: 0,
            countD: 0,
            delayD: 0,
            countE: 0,
            delayE: 0,
            countF: 0,
            delayF: 0,
            countG: 0,
            delayG: 0,
            countH: 0,
            delayH: 0,
            countI: 0,
            delayI: 0,
            countJ: 0,
            delayJ: 0,
            countK: 0,
            delayK: 0,
            countL: 0,
            delayL: 0,
            countM: 0,
            delayM: 0,
            feedbackAL: 0.0,
            feedbackBL: 0.0,
            feedbackCL: 0.0,
            feedbackDL: 0.0,
            feedbackEL: 0.0,
            feedbackFL: 0.0,
            feedbackGL: 0.0,
            feedbackHL: 0.0,
            feedbackAR: 0.0,
            feedbackBR: 0.0,
            feedbackCR: 0.0,
            feedbackDR: 0.0,
            feedbackER: 0.0,
            feedbackFR: 0.0,
            feedbackGR: 0.0,
            feedbackHR: 0.0,
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
            F: 0.0,
            G: 0.0,
            clearState: true,
            tailFadeOutLen: 44100,
            tailFadeOutCounter: (-1),
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.reset_tail();
    }

    fn reset_tail(&mut self) {
        {
            let mut x: i32 = 0;
            while (x < 11) {
                self.biquadA[(x) as usize] = 0_f64;
                self.biquadB[(x) as usize] = 0_f64;
                self.biquadC[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
            }
        }
        self.feedbackAL = {
            let __t = 0_f64;
            self.feedbackAR = __t;
            __t
        };
        self.feedbackBL = {
            let __t = 0_f64;
            self.feedbackBR = __t;
            __t
        };
        self.feedbackCL = {
            let __t = 0_f64;
            self.feedbackCR = __t;
            __t
        };
        self.feedbackDL = {
            let __t = 0_f64;
            self.feedbackDR = __t;
            __t
        };
        self.feedbackEL = {
            let __t = 0_f64;
            self.feedbackER = __t;
            __t
        };
        self.feedbackFL = {
            let __t = 0_f64;
            self.feedbackFR = __t;
            __t
        };
        self.feedbackGL = {
            let __t = 0_f64;
            self.feedbackGR = __t;
            __t
        };
        self.feedbackHL = {
            let __t = 0_f64;
            self.feedbackHR = __t;
            __t
        };
        let mut count: i32 = 0;
        {
            count = 0;
            while (count < 8110) {
                self.aAL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aAR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 7510) {
                self.aBL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aBR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 7310) {
                self.aCL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aCR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 6910) {
                self.aDL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aDR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 6310) {
                self.aEL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aER[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 6110) {
                self.aFL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aFR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 5510) {
                self.aGL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aGR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4910) {
                self.aHL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aHR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4510) {
                self.aIL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aIR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4310) {
                self.aJL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aJR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 3910) {
                self.aKL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aKR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 3310) {
                self.aLL[(count) as usize] = {
                    let __t = 0_f64;
                    self.aLR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        self.countA = 1;
        self.delayA = 79;
        self.countB = 1;
        self.delayB = 73;
        self.countC = 1;
        self.delayC = 71;
        self.countD = 1;
        self.delayD = 67;
        self.countE = 1;
        self.delayE = 61;
        self.countF = 1;
        self.delayF = 59;
        self.countG = 1;
        self.delayG = 53;
        self.countH = 1;
        self.delayH = 47;
        self.countI = 1;
        self.delayI = 43;
        self.countJ = 1;
        self.delayJ = 41;
        self.countK = 1;
        self.delayK = 37;
        self.countL = 1;
        self.delayL = 31;
        self.A = ((1_f64) as f32);
        self.B = ((0_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = 0_f32;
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

impl AirWin for Infinity {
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
                    vst_strncpy(text, "Filter");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Damping");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Size");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Mix");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Clear Reverb");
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
                    vst_strncpy(
                        text,
                        (if (((if isExternal { extVal } else { self.E }) as f64) < 0.5_f64) {
                            "Off"
                        } else {
                            "On"
                        }),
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
        if (index != 4) {
            vst_strncpy(text, "%");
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
        if (self.tailFadeOutCounter == (-1)) {
            if self.clearState {
                if (self.E < 0.5_f32) {
                    self.clearState = false;
                }
            } else {
                if (self.E >= 0.5_f32) {
                    self.clearState = true;
                    self.tailFadeOutCounter = 0;
                    self.tailFadeOutLen = ((self.base.sr * 0.02_f64) as i32);
                }
            }
        }
        let mut in1: usize = 0;
        let mut in2: usize = 0;
        let mut out1: usize = 0;
        let mut out2: usize = 0;
        self.biquadC[0] = {
            let __t = {
                let __t =
                    (((pow(((self.A) as f64), ((2) as f64)) * 9900_f64) + 100_f64) / self.base.sr);
                self.biquadA[0] = __t;
                __t
            };
            self.biquadB[0] = __t;
            __t
        };
        self.biquadA[1] = 0.6180339887498949_f64;
        self.biquadB[1] = ((((self.A) as f64) * 0.5_f64) + 0.11803398874989485_f64);
        self.biquadC[1] = 0.5_f64;
        let mut K: f64 = tan((3.1415926535897931_f64 * self.biquadA[0]));
        let mut norm: f64 = (1_f64 / ((1_f64 + (K / self.biquadA[1])) + (K * K)));
        self.biquadA[2] = ((K * K) * norm);
        self.biquadA[3] = (2_f64 * self.biquadA[2]);
        self.biquadA[4] = self.biquadA[2];
        self.biquadA[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.biquadA[6] = (((1_f64 - (K / self.biquadA[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.biquadA[0]));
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
        let mut damping: f64 = (pow(((self.B) as f64), ((2) as f64)) * 0.5_f64);
        let mut size: f64 = ((pow(((self.C) as f64), ((2) as f64)) * 90_f64) + 10_f64);
        let mut wet: f64 = ((self.D) as f64);
        self.delayA = ((((79) as f64) * size) as i32);
        self.delayB = ((((73) as f64) * size) as i32);
        self.delayC = ((((71) as f64) * size) as i32);
        self.delayD = ((((67) as f64) * size) as i32);
        self.delayE = ((((61) as f64) * size) as i32);
        self.delayF = ((((59) as f64) * size) as i32);
        self.delayG = ((((53) as f64) * size) as i32);
        self.delayH = ((((47) as f64) * size) as i32);
        self.delayI = ((((43) as f64) * size) as i32);
        self.delayJ = ((((41) as f64) * size) as i32);
        self.delayK = ((((37) as f64) * size) as i32);
        self.delayL = ((((31) as f64) * size) as i32);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            let mut tempSampleL: f64 = ((inputSampleL * self.biquadA[2]) + self.biquadA[7]);
            self.biquadA[7] = (((inputSampleL * self.biquadA[3])
                - (tempSampleL * self.biquadA[5]))
                + self.biquadA[8]);
            self.biquadA[8] = ((inputSampleL * self.biquadA[4]) - (tempSampleL * self.biquadA[6]));
            inputSampleL = tempSampleL;
            let mut tempSampleR: f64 = ((inputSampleR * self.biquadA[2]) + self.biquadA[9]);
            self.biquadA[9] = (((inputSampleR * self.biquadA[3])
                - (tempSampleR * self.biquadA[5]))
                + self.biquadA[10]);
            self.biquadA[10] = ((inputSampleR * self.biquadA[4]) - (tempSampleR * self.biquadA[6]));
            inputSampleR = tempSampleR;
            inputSampleL *= wet;
            inputSampleR *= wet;
            inputSampleL *= 0.5_f64;
            inputSampleR *= 0.5_f64;
            let mut allpassIL: f64 = inputSampleL;
            let mut allpassJL: f64 = inputSampleL;
            let mut allpassKL: f64 = inputSampleL;
            let mut allpassLL: f64 = inputSampleL;
            let mut allpassIR: f64 = inputSampleR;
            let mut allpassJR: f64 = inputSampleR;
            let mut allpassKR: f64 = inputSampleR;
            let mut allpassLR: f64 = inputSampleR;
            let mut allpasstemp: i32 = (self.countI).wrapping_add(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                allpasstemp = 0;
            }
            allpassIL -= (self.aIL[(allpasstemp) as usize] * 0.5_f64);
            self.aIL[(self.countI) as usize] = allpassIL;
            allpassIL *= 0.5_f64;
            allpassIR -= (self.aIR[(allpasstemp) as usize] * 0.5_f64);
            self.aIR[(self.countI) as usize] = allpassIR;
            allpassIR *= 0.5_f64;
            self.countI = self.countI.wrapping_add(1);
            if ((self.countI < 0) || (self.countI > self.delayI)) {
                self.countI = 0;
            }
            allpassIL += (self.aIL[(self.countI) as usize]);
            allpassIR += (self.aIR[(self.countI) as usize]);
            allpasstemp = (self.countJ).wrapping_add(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                allpasstemp = 0;
            }
            allpassJL -= (self.aJL[(allpasstemp) as usize] * 0.5_f64);
            self.aJL[(self.countJ) as usize] = allpassJL;
            allpassJL *= 0.5_f64;
            allpassJR -= (self.aJR[(allpasstemp) as usize] * 0.5_f64);
            self.aJR[(self.countJ) as usize] = allpassJR;
            allpassJR *= 0.5_f64;
            self.countJ = self.countJ.wrapping_add(1);
            if ((self.countJ < 0) || (self.countJ > self.delayJ)) {
                self.countJ = 0;
            }
            allpassJL += (self.aJL[(self.countJ) as usize]);
            allpassJR += (self.aJR[(self.countJ) as usize]);
            allpasstemp = (self.countK).wrapping_add(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                allpasstemp = 0;
            }
            allpassKL -= (self.aKL[(allpasstemp) as usize] * 0.5_f64);
            self.aKL[(self.countK) as usize] = allpassKL;
            allpassKL *= 0.5_f64;
            allpassKR -= (self.aKR[(allpasstemp) as usize] * 0.5_f64);
            self.aKR[(self.countK) as usize] = allpassKR;
            allpassKR *= 0.5_f64;
            self.countK = self.countK.wrapping_add(1);
            if ((self.countK < 0) || (self.countK > self.delayK)) {
                self.countK = 0;
            }
            allpassKL += (self.aKL[(self.countK) as usize]);
            allpassKR += (self.aKR[(self.countK) as usize]);
            allpasstemp = (self.countL).wrapping_add(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                allpasstemp = 0;
            }
            allpassLL -= (self.aLL[(allpasstemp) as usize] * 0.5_f64);
            self.aLL[(self.countL) as usize] = allpassLL;
            allpassLL *= 0.5_f64;
            allpassLR -= (self.aLR[(allpasstemp) as usize] * 0.5_f64);
            self.aLR[(self.countL) as usize] = allpassLR;
            allpassLR *= 0.5_f64;
            self.countL = self.countL.wrapping_add(1);
            if ((self.countL < 0) || (self.countL > self.delayL)) {
                self.countL = 0;
            }
            allpassLL += (self.aLL[(self.countL) as usize]);
            allpassLR += (self.aLR[(self.countL) as usize]);
            self.aAL[(self.countA) as usize] = (allpassLL + self.feedbackAL);
            self.aBL[(self.countB) as usize] = (allpassKL + self.feedbackBL);
            self.aCL[(self.countC) as usize] = (allpassJL + self.feedbackCL);
            self.aDL[(self.countD) as usize] = (allpassIL + self.feedbackDL);
            self.aEL[(self.countE) as usize] = (allpassIL + self.feedbackEL);
            self.aFL[(self.countF) as usize] = (allpassJL + self.feedbackFL);
            self.aGL[(self.countG) as usize] = (allpassKL + self.feedbackGL);
            self.aHL[(self.countH) as usize] = (allpassLL + self.feedbackHL);
            self.aAR[(self.countA) as usize] = (allpassLR + self.feedbackAR);
            self.aBR[(self.countB) as usize] = (allpassKR + self.feedbackBR);
            self.aCR[(self.countC) as usize] = (allpassJR + self.feedbackCR);
            self.aDR[(self.countD) as usize] = (allpassIR + self.feedbackDR);
            self.aER[(self.countE) as usize] = (allpassIR + self.feedbackER);
            self.aFR[(self.countF) as usize] = (allpassJR + self.feedbackFR);
            self.aGR[(self.countG) as usize] = (allpassKR + self.feedbackGR);
            self.aHR[(self.countH) as usize] = (allpassLR + self.feedbackHR);
            self.countA = self.countA.wrapping_add(1);
            if ((self.countA < 0) || (self.countA > self.delayA)) {
                self.countA = 0;
            }
            self.countB = self.countB.wrapping_add(1);
            if ((self.countB < 0) || (self.countB > self.delayB)) {
                self.countB = 0;
            }
            self.countC = self.countC.wrapping_add(1);
            if ((self.countC < 0) || (self.countC > self.delayC)) {
                self.countC = 0;
            }
            self.countD = self.countD.wrapping_add(1);
            if ((self.countD < 0) || (self.countD > self.delayD)) {
                self.countD = 0;
            }
            self.countE = self.countE.wrapping_add(1);
            if ((self.countE < 0) || (self.countE > self.delayE)) {
                self.countE = 0;
            }
            self.countF = self.countF.wrapping_add(1);
            if ((self.countF < 0) || (self.countF > self.delayF)) {
                self.countF = 0;
            }
            self.countG = self.countG.wrapping_add(1);
            if ((self.countG < 0) || (self.countG > self.delayG)) {
                self.countG = 0;
            }
            self.countH = self.countH.wrapping_add(1);
            if ((self.countH < 0) || (self.countH > self.delayH)) {
                self.countH = 0;
            }
            let mut infiniteAL: f64 = (self.aAL[((self.countA).wrapping_sub(
                (if (self.countA > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (damping - floor(damping))));
            infiniteAL += (self.aAL[(((self.countA).wrapping_add(1)).wrapping_sub(
                (if ((self.countA).wrapping_add(1) > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (damping - floor(damping)));
            let mut infiniteBL: f64 = self.aBL[((self.countB).wrapping_sub(
                (if (self.countB > self.delayB) {
                    (self.delayB).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteCL: f64 = self.aCL[((self.countC).wrapping_sub(
                (if (self.countC > self.delayC) {
                    (self.delayC).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteDL: f64 = self.aDL[((self.countD).wrapping_sub(
                (if (self.countD > self.delayD) {
                    (self.delayD).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteAR: f64 = (self.aAR[((self.countA).wrapping_sub(
                (if (self.countA > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (damping - floor(damping))));
            infiniteAR += (self.aAR[(((self.countA).wrapping_add(1)).wrapping_sub(
                (if ((self.countA).wrapping_add(1) > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (damping - floor(damping)));
            let mut infiniteBR: f64 = self.aBR[((self.countB).wrapping_sub(
                (if (self.countB > self.delayB) {
                    (self.delayB).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteCR: f64 = self.aCR[((self.countC).wrapping_sub(
                (if (self.countC > self.delayC) {
                    (self.delayC).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteDR: f64 = self.aDR[((self.countD).wrapping_sub(
                (if (self.countD > self.delayD) {
                    (self.delayD).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteEL: f64 = (self.aEL[((self.countE).wrapping_sub(
                (if (self.countE > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (damping - floor(damping))));
            infiniteEL += (self.aEL[(((self.countE).wrapping_add(1)).wrapping_sub(
                (if ((self.countE).wrapping_add(1) > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (damping - floor(damping)));
            let mut infiniteFL: f64 = self.aFL[((self.countF).wrapping_sub(
                (if (self.countF > self.delayF) {
                    (self.delayF).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteGL: f64 = self.aGL[((self.countG).wrapping_sub(
                (if (self.countG > self.delayG) {
                    (self.delayG).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteHL: f64 = self.aHL[((self.countH).wrapping_sub(
                (if (self.countH > self.delayH) {
                    (self.delayH).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteER: f64 = (self.aER[((self.countE).wrapping_sub(
                (if (self.countE > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (damping - floor(damping))));
            infiniteER += (self.aER[(((self.countE).wrapping_add(1)).wrapping_sub(
                (if ((self.countE).wrapping_add(1) > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (damping - floor(damping)));
            let mut infiniteFR: f64 = self.aFR[((self.countF).wrapping_sub(
                (if (self.countF > self.delayF) {
                    (self.delayF).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteGR: f64 = self.aGR[((self.countG).wrapping_sub(
                (if (self.countG > self.delayG) {
                    (self.delayG).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut infiniteHR: f64 = self.aHR[((self.countH).wrapping_sub(
                (if (self.countH > self.delayH) {
                    (self.delayH).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize];
            let mut dialBackAL: f64 = 0.5_f64;
            let mut dialBackEL: f64 = 0.5_f64;
            let mut dialBackDryL: f64 = 0.5_f64;
            if (fabs(infiniteAL) > 0.40000000000000002_f64) {
                dialBackAL -=
                    ((fabs(infiniteAL) - 0.40000000000000002_f64) * 0.20000000000000001_f64);
            }
            if (fabs(infiniteEL) > 0.40000000000000002_f64) {
                dialBackEL -=
                    ((fabs(infiniteEL) - 0.40000000000000002_f64) * 0.20000000000000001_f64);
            }
            if (fabs(drySampleL) > 0.40000000000000002_f64) {
                dialBackDryL -=
                    ((fabs(drySampleL) - 0.40000000000000002_f64) * 0.20000000000000001_f64);
            }
            let mut dialBackAR: f64 = 0.5_f64;
            let mut dialBackER: f64 = 0.5_f64;
            let mut dialBackDryR: f64 = 0.5_f64;
            if (fabs(infiniteAR) > 0.40000000000000002_f64) {
                dialBackAR -=
                    ((fabs(infiniteAR) - 0.40000000000000002_f64) * 0.20000000000000001_f64);
            }
            if (fabs(infiniteER) > 0.40000000000000002_f64) {
                dialBackER -=
                    ((fabs(infiniteER) - 0.40000000000000002_f64) * 0.20000000000000001_f64);
            }
            if (fabs(drySampleR) > 0.40000000000000002_f64) {
                dialBackDryR -=
                    ((fabs(drySampleR) - 0.40000000000000002_f64) * 0.20000000000000001_f64);
            }
            self.feedbackAL =
                ((infiniteAL - ((infiniteBL + infiniteCL) + infiniteDL)) * dialBackAL);
            self.feedbackBL =
                ((infiniteBL - ((infiniteAL + infiniteCL) + infiniteDL)) * dialBackDryL);
            self.feedbackCL =
                ((infiniteCL - ((infiniteAL + infiniteBL) + infiniteDL)) * dialBackDryL);
            self.feedbackDL =
                ((infiniteDL - ((infiniteAL + infiniteBL) + infiniteCL)) * dialBackDryL);
            self.feedbackEL =
                ((infiniteEL - ((infiniteFL + infiniteGL) + infiniteHL)) * dialBackEL);
            self.feedbackFL =
                ((infiniteFL - ((infiniteEL + infiniteGL) + infiniteHL)) * dialBackDryL);
            self.feedbackGL =
                ((infiniteGL - ((infiniteEL + infiniteFL) + infiniteHL)) * dialBackDryL);
            self.feedbackHL =
                ((infiniteHL - ((infiniteEL + infiniteFL) + infiniteGL)) * dialBackDryL);
            self.feedbackAR =
                ((infiniteAR - ((infiniteBR + infiniteCR) + infiniteDR)) * dialBackAR);
            self.feedbackBR =
                ((infiniteBR - ((infiniteAR + infiniteCR) + infiniteDR)) * dialBackDryR);
            self.feedbackCR =
                ((infiniteCR - ((infiniteAR + infiniteBR) + infiniteDR)) * dialBackDryR);
            self.feedbackDR =
                ((infiniteDR - ((infiniteAR + infiniteBR) + infiniteCR)) * dialBackDryR);
            self.feedbackER =
                ((infiniteER - ((infiniteFR + infiniteGR) + infiniteHR)) * dialBackER);
            self.feedbackFR =
                ((infiniteFR - ((infiniteER + infiniteGR) + infiniteHR)) * dialBackDryR);
            self.feedbackGR =
                ((infiniteGR - ((infiniteER + infiniteFR) + infiniteHR)) * dialBackDryR);
            self.feedbackHR =
                ((infiniteHR - ((infiniteER + infiniteFR) + infiniteGR)) * dialBackDryR);
            inputSampleL = ((((((((infiniteAL + infiniteBL) + infiniteCL) + infiniteDL)
                + infiniteEL)
                + infiniteFL)
                + infiniteGL)
                + infiniteHL)
                / 8_f64);
            inputSampleR = ((((((((infiniteAR + infiniteBR) + infiniteCR) + infiniteDR)
                + infiniteER)
                + infiniteFR)
                + infiniteGR)
                + infiniteHR)
                / 8_f64);
            tempSampleL = ((inputSampleL * self.biquadB[2]) + self.biquadB[7]);
            self.biquadB[7] = (((inputSampleL * self.biquadB[3])
                - (tempSampleL * self.biquadB[5]))
                + self.biquadB[8]);
            self.biquadB[8] = ((inputSampleL * self.biquadB[4]) - (tempSampleL * self.biquadB[6]));
            inputSampleL = tempSampleL;
            tempSampleR = ((inputSampleR * self.biquadB[2]) + self.biquadB[9]);
            self.biquadB[9] = (((inputSampleR * self.biquadB[3])
                - (tempSampleR * self.biquadB[5]))
                + self.biquadB[10]);
            self.biquadB[10] = ((inputSampleR * self.biquadB[4]) - (tempSampleR * self.biquadB[6]));
            inputSampleR = tempSampleR;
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
            inputSampleL = asin(inputSampleL);
            inputSampleR = asin(inputSampleR);
            tempSampleL = ((inputSampleL * self.biquadC[2]) + self.biquadC[7]);
            self.biquadC[7] = (((inputSampleL * self.biquadC[3])
                - (tempSampleL * self.biquadC[5]))
                + self.biquadC[8]);
            self.biquadC[8] = ((inputSampleL * self.biquadC[4]) - (tempSampleL * self.biquadC[6]));
            inputSampleL = tempSampleL;
            tempSampleR = ((inputSampleR * self.biquadC[2]) + self.biquadC[9]);
            self.biquadC[9] = (((inputSampleR * self.biquadC[3])
                - (tempSampleR * self.biquadC[5]))
                + self.biquadC[10]);
            self.biquadC[10] = ((inputSampleR * self.biquadC[4]) - (tempSampleR * self.biquadC[6]));
            inputSampleR = tempSampleR;
            if (self.tailFadeOutCounter >= 0) {
                let mut fadeGain: f32 = (1_f32
                    - ((1_f32 / ((self.tailFadeOutLen) as f32))
                        * ((self.tailFadeOutCounter) as f32)));
                inputSampleL =
                    (((inputSampleL * wet) * ((fadeGain) as f64)) + (drySampleL * (1_f64 - wet)));
                inputSampleR =
                    (((inputSampleR * wet) * ((fadeGain) as f64)) + (drySampleR * (1_f64 - wet)));
                self.tailFadeOutCounter = self.tailFadeOutCounter.wrapping_add(1);
                if (self.tailFadeOutCounter == self.tailFadeOutLen) {
                    self.tailFadeOutCounter = (-1);
                    self.reset_tail();
                }
            } else {
                if (wet != 1_f64) {
                    inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                    inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
                }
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
