// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows MatrixVerb: port of `libs/airwindows/src/{MatrixVerb.h, MatrixVerb.cpp, MatrixVerbProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 7;

pub struct MatrixVerb {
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
    vibAL: f64,
    depthA: f64,
    feedbackBL: f64,
    vibBL: f64,
    depthB: f64,
    feedbackCL: f64,
    vibCL: f64,
    depthC: f64,
    feedbackDL: f64,
    vibDL: f64,
    depthD: f64,
    feedbackEL: f64,
    vibEL: f64,
    depthE: f64,
    feedbackFL: f64,
    vibFL: f64,
    depthF: f64,
    feedbackGL: f64,
    vibGL: f64,
    depthG: f64,
    feedbackHL: f64,
    vibHL: f64,
    depthH: f64,
    feedbackAR: f64,
    vibAR: f64,
    feedbackBR: f64,
    vibBR: f64,
    feedbackCR: f64,
    vibCR: f64,
    feedbackDR: f64,
    vibDR: f64,
    feedbackER: f64,
    vibER: f64,
    feedbackFR: f64,
    vibFR: f64,
    feedbackGR: f64,
    vibGR: f64,
    feedbackHR: f64,
    vibHR: f64,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
    G: f32,
}

impl MatrixVerb {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(MatrixVerb {
            base: AwBase::new(7),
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
            vibAL: 0.0,
            depthA: 0.0,
            feedbackBL: 0.0,
            vibBL: 0.0,
            depthB: 0.0,
            feedbackCL: 0.0,
            vibCL: 0.0,
            depthC: 0.0,
            feedbackDL: 0.0,
            vibDL: 0.0,
            depthD: 0.0,
            feedbackEL: 0.0,
            vibEL: 0.0,
            depthE: 0.0,
            feedbackFL: 0.0,
            vibFL: 0.0,
            depthF: 0.0,
            feedbackGL: 0.0,
            vibGL: 0.0,
            depthG: 0.0,
            feedbackHL: 0.0,
            vibHL: 0.0,
            depthH: 0.0,
            feedbackAR: 0.0,
            vibAR: 0.0,
            feedbackBR: 0.0,
            vibBR: 0.0,
            feedbackCR: 0.0,
            vibCR: 0.0,
            feedbackDR: 0.0,
            vibDR: 0.0,
            feedbackER: 0.0,
            vibER: 0.0,
            feedbackFR: 0.0,
            vibFR: 0.0,
            feedbackGR: 0.0,
            vibGR: 0.0,
            feedbackHR: 0.0,
            vibHR: 0.0,
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
            F: 0.0,
            G: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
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
        {
            count = 0;
            while (count < 3110) {
                self.aML[(count) as usize] = {
                    let __t = 0_f64;
                    self.aMR[(count) as usize] = __t;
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
        self.countM = 1;
        self.delayM = 29;
        self.depthA = 0.003251_f64;
        self.depthB = 0.0029989999999999999_f64;
        self.depthC = 0.0029169999999999999_f64;
        self.depthD = 0.0027490000000000001_f64;
        self.depthE = 0.002503_f64;
        self.depthF = 0.0024229999999999998_f64;
        self.depthG = 0.0021459999999999999_f64;
        self.depthH = 0.002088_f64;
        self.vibAL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibBL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibCL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibDL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibEL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibFL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibGL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibHL = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibAR = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibBR = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibCR = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibDR = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibER = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibFR = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibGR = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.vibHR = (((self.base.rand()).wrapping_mul((-2147483647))) as f64);
        self.A = ((1_f64) as f32);
        self.B = ((0_f64) as f32);
        self.C = ((0_f64) as f32);
        self.D = ((0_f64) as f32);
        self.E = ((0.5_f64) as f32);
        self.F = ((0.5_f64) as f32);
        self.G = ((1_f64) as f32);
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

impl AirWin for MatrixVerb {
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
                6 => {
                    self.G = value;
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
                6 => {
                    return self.G;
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
                    vst_strncpy(text, "Speed");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Modulation");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Size");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "Flavor");
                    break 'sw1;
                }
                6 => {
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
                6 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.G }) as f64) * 100_f64) as f32),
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
        self.biquadC[0] = {
            let __t = {
                let __t = (((((self.A) as f64) * 9000_f64) + 1000_f64) / self.base.sr);
                self.biquadA[0] = __t;
                __t
            };
            self.biquadB[0] = __t;
            __t
        };
        self.biquadA[1] = 1.6180339887498949_f64;
        self.biquadB[1] = 0.6180339887498949_f64;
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
        let mut vibSpeed: f64 = (0.059999999999999998_f64 + ((self.C) as f64));
        let mut vibDepth: f64 = ((0.027_f64 + pow(((self.D) as f64), ((3) as f64))) * 100_f64);
        let mut size: f64 = ((pow(((self.E) as f64), ((2) as f64)) * 90_f64) + 10_f64);
        let mut depthFactor: f64 = (1_f64
            - pow(
                (1_f64
                    - (0.81999999999999995_f64
                        - ((((self.B) as f64) * 0.5_f64) + (size * 0.002_f64)))),
                ((4) as f64),
            ));
        let mut blend: f64 = (0.95499999999999996_f64 - (size * 0.0070000000000000001_f64));
        let mut crossmod: f64 = ((((self.F) as f64) - 0.5_f64) * 2_f64);
        crossmod = (pow(crossmod, ((3) as f64)) * 0.5_f64);
        let mut regen: f64 = (depthFactor * (0.5_f64 - (fabs(crossmod) * 0.031_f64)));
        let mut wet: f64 = ((self.G) as f64);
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
        self.delayM = (((((29) as f64) * size) - ((((56) as f64) * size) * fabs(crossmod))) as i32);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.aML[(self.countM) as usize] = inputSampleL;
            self.aMR[(self.countM) as usize] = inputSampleR;
            self.countM = self.countM.wrapping_add(1);
            if ((self.countM < 0) || (self.countM > self.delayM)) {
                self.countM = 0;
            }
            inputSampleL = self.aML[(self.countM) as usize];
            inputSampleR = self.aMR[(self.countM) as usize];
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
            inputSampleL = sin(inputSampleL);
            inputSampleR = sin(inputSampleR);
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
            self.vibAL += (self.depthA * vibSpeed);
            self.vibBL += (self.depthB * vibSpeed);
            self.vibCL += (self.depthC * vibSpeed);
            self.vibDL += (self.depthD * vibSpeed);
            self.vibEL += (self.depthE * vibSpeed);
            self.vibFL += (self.depthF * vibSpeed);
            self.vibGL += (self.depthG * vibSpeed);
            self.vibHL += (self.depthH * vibSpeed);
            self.vibAR += (self.depthA * vibSpeed);
            self.vibBR += (self.depthB * vibSpeed);
            self.vibCR += (self.depthC * vibSpeed);
            self.vibDR += (self.depthD * vibSpeed);
            self.vibER += (self.depthE * vibSpeed);
            self.vibFR += (self.depthF * vibSpeed);
            self.vibGR += (self.depthG * vibSpeed);
            self.vibHR += (self.depthH * vibSpeed);
            let mut offsetAL: f64 = ((sin(self.vibAL) + 1_f64) * vibDepth);
            let mut offsetBL: f64 = ((sin(self.vibBL) + 1_f64) * vibDepth);
            let mut offsetCL: f64 = ((sin(self.vibCL) + 1_f64) * vibDepth);
            let mut offsetDL: f64 = ((sin(self.vibDL) + 1_f64) * vibDepth);
            let mut offsetEL: f64 = ((sin(self.vibEL) + 1_f64) * vibDepth);
            let mut offsetFL: f64 = ((sin(self.vibFL) + 1_f64) * vibDepth);
            let mut offsetGL: f64 = ((sin(self.vibGL) + 1_f64) * vibDepth);
            let mut offsetHL: f64 = ((sin(self.vibHL) + 1_f64) * vibDepth);
            let mut offsetAR: f64 = ((sin(self.vibAR) + 1_f64) * vibDepth);
            let mut offsetBR: f64 = ((sin(self.vibBR) + 1_f64) * vibDepth);
            let mut offsetCR: f64 = ((sin(self.vibCR) + 1_f64) * vibDepth);
            let mut offsetDR: f64 = ((sin(self.vibDR) + 1_f64) * vibDepth);
            let mut offsetER: f64 = ((sin(self.vibER) + 1_f64) * vibDepth);
            let mut offsetFR: f64 = ((sin(self.vibFR) + 1_f64) * vibDepth);
            let mut offsetGR: f64 = ((sin(self.vibGR) + 1_f64) * vibDepth);
            let mut offsetHR: f64 = ((sin(self.vibHR) + 1_f64) * vibDepth);
            let mut workingAL: i32 = ((((self.countA) as f64) + offsetAL) as i32);
            let mut workingBL: i32 = ((((self.countB) as f64) + offsetBL) as i32);
            let mut workingCL: i32 = ((((self.countC) as f64) + offsetCL) as i32);
            let mut workingDL: i32 = ((((self.countD) as f64) + offsetDL) as i32);
            let mut workingEL: i32 = ((((self.countE) as f64) + offsetEL) as i32);
            let mut workingFL: i32 = ((((self.countF) as f64) + offsetFL) as i32);
            let mut workingGL: i32 = ((((self.countG) as f64) + offsetGL) as i32);
            let mut workingHL: i32 = ((((self.countH) as f64) + offsetHL) as i32);
            let mut workingAR: i32 = ((((self.countA) as f64) + offsetAR) as i32);
            let mut workingBR: i32 = ((((self.countB) as f64) + offsetBR) as i32);
            let mut workingCR: i32 = ((((self.countC) as f64) + offsetCR) as i32);
            let mut workingDR: i32 = ((((self.countD) as f64) + offsetDR) as i32);
            let mut workingER: i32 = ((((self.countE) as f64) + offsetER) as i32);
            let mut workingFR: i32 = ((((self.countF) as f64) + offsetFR) as i32);
            let mut workingGR: i32 = ((((self.countG) as f64) + offsetGR) as i32);
            let mut workingHR: i32 = ((((self.countH) as f64) + offsetHR) as i32);
            let mut interpolAL: f64 = (self.aAL[((workingAL).wrapping_sub(
                (if (workingAL > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetAL - floor(offsetAL))));
            interpolAL += (self.aAL[(((workingAL).wrapping_add(1)).wrapping_sub(
                (if ((workingAL).wrapping_add(1) > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetAL - floor(offsetAL)));
            let mut interpolBL: f64 = (self.aBL[((workingBL).wrapping_sub(
                (if (workingBL > self.delayB) {
                    (self.delayB).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetBL - floor(offsetBL))));
            interpolBL += (self.aBL[(((workingBL).wrapping_add(1)).wrapping_sub(
                (if ((workingBL).wrapping_add(1) > self.delayB) {
                    (self.delayB).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetBL - floor(offsetBL)));
            let mut interpolCL: f64 = (self.aCL[((workingCL).wrapping_sub(
                (if (workingCL > self.delayC) {
                    (self.delayC).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetCL - floor(offsetCL))));
            interpolCL += (self.aCL[(((workingCL).wrapping_add(1)).wrapping_sub(
                (if ((workingCL).wrapping_add(1) > self.delayC) {
                    (self.delayC).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetCL - floor(offsetCL)));
            let mut interpolDL: f64 = (self.aDL[((workingDL).wrapping_sub(
                (if (workingDL > self.delayD) {
                    (self.delayD).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetDL - floor(offsetDL))));
            interpolDL += (self.aDL[(((workingDL).wrapping_add(1)).wrapping_sub(
                (if ((workingDL).wrapping_add(1) > self.delayD) {
                    (self.delayD).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetDL - floor(offsetDL)));
            let mut interpolEL: f64 = (self.aEL[((workingEL).wrapping_sub(
                (if (workingEL > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetEL - floor(offsetEL))));
            interpolEL += (self.aEL[(((workingEL).wrapping_add(1)).wrapping_sub(
                (if ((workingEL).wrapping_add(1) > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetEL - floor(offsetEL)));
            let mut interpolFL: f64 = (self.aFL[((workingFL).wrapping_sub(
                (if (workingFL > self.delayF) {
                    (self.delayF).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetFL - floor(offsetFL))));
            interpolFL += (self.aFL[(((workingFL).wrapping_add(1)).wrapping_sub(
                (if ((workingFL).wrapping_add(1) > self.delayF) {
                    (self.delayF).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetFL - floor(offsetFL)));
            let mut interpolGL: f64 = (self.aGL[((workingGL).wrapping_sub(
                (if (workingGL > self.delayG) {
                    (self.delayG).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetGL - floor(offsetGL))));
            interpolGL += (self.aGL[(((workingGL).wrapping_add(1)).wrapping_sub(
                (if ((workingGL).wrapping_add(1) > self.delayG) {
                    (self.delayG).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetGL - floor(offsetGL)));
            let mut interpolHL: f64 = (self.aHL[((workingHL).wrapping_sub(
                (if (workingHL > self.delayH) {
                    (self.delayH).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetHL - floor(offsetHL))));
            interpolHL += (self.aHL[(((workingHL).wrapping_add(1)).wrapping_sub(
                (if ((workingHL).wrapping_add(1) > self.delayH) {
                    (self.delayH).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetHL - floor(offsetHL)));
            let mut interpolAR: f64 = (self.aAR[((workingAR).wrapping_sub(
                (if (workingAR > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetAR - floor(offsetAR))));
            interpolAR += (self.aAR[(((workingAR).wrapping_add(1)).wrapping_sub(
                (if ((workingAR).wrapping_add(1) > self.delayA) {
                    (self.delayA).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetAR - floor(offsetAR)));
            let mut interpolBR: f64 = (self.aBR[((workingBR).wrapping_sub(
                (if (workingBR > self.delayB) {
                    (self.delayB).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetBR - floor(offsetBR))));
            interpolBR += (self.aBR[(((workingBR).wrapping_add(1)).wrapping_sub(
                (if ((workingBR).wrapping_add(1) > self.delayB) {
                    (self.delayB).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetBR - floor(offsetBR)));
            let mut interpolCR: f64 = (self.aCR[((workingCR).wrapping_sub(
                (if (workingCR > self.delayC) {
                    (self.delayC).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetCR - floor(offsetCR))));
            interpolCR += (self.aCR[(((workingCR).wrapping_add(1)).wrapping_sub(
                (if ((workingCR).wrapping_add(1) > self.delayC) {
                    (self.delayC).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetCR - floor(offsetCR)));
            let mut interpolDR: f64 = (self.aDR[((workingDR).wrapping_sub(
                (if (workingDR > self.delayD) {
                    (self.delayD).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetDR - floor(offsetDR))));
            interpolDR += (self.aDR[(((workingDR).wrapping_add(1)).wrapping_sub(
                (if ((workingDR).wrapping_add(1) > self.delayD) {
                    (self.delayD).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetDR - floor(offsetDR)));
            let mut interpolER: f64 = (self.aER[((workingER).wrapping_sub(
                (if (workingER > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetER - floor(offsetER))));
            interpolER += (self.aER[(((workingER).wrapping_add(1)).wrapping_sub(
                (if ((workingER).wrapping_add(1) > self.delayE) {
                    (self.delayE).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetER - floor(offsetER)));
            let mut interpolFR: f64 = (self.aFR[((workingFR).wrapping_sub(
                (if (workingFR > self.delayF) {
                    (self.delayF).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetFR - floor(offsetFR))));
            interpolFR += (self.aFR[(((workingFR).wrapping_add(1)).wrapping_sub(
                (if ((workingFR).wrapping_add(1) > self.delayF) {
                    (self.delayF).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetFR - floor(offsetFR)));
            let mut interpolGR: f64 = (self.aGR[((workingGR).wrapping_sub(
                (if (workingGR > self.delayG) {
                    (self.delayG).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetGR - floor(offsetGR))));
            interpolGR += (self.aGR[(((workingGR).wrapping_add(1)).wrapping_sub(
                (if ((workingGR).wrapping_add(1) > self.delayG) {
                    (self.delayG).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetGR - floor(offsetGR)));
            let mut interpolHR: f64 = (self.aHR[((workingHR).wrapping_sub(
                (if (workingHR > self.delayH) {
                    (self.delayH).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetHR - floor(offsetHR))));
            interpolHR += (self.aHR[(((workingHR).wrapping_add(1)).wrapping_sub(
                (if ((workingHR).wrapping_add(1) > self.delayH) {
                    (self.delayH).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetHR - floor(offsetHR)));
            interpolAL = (((1_f64 - blend) * interpolAL)
                + (self.aAL[((workingAL).wrapping_sub(
                    (if (workingAL > self.delayA) {
                        (self.delayA).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolBL = (((1_f64 - blend) * interpolBL)
                + (self.aBL[((workingBL).wrapping_sub(
                    (if (workingBL > self.delayB) {
                        (self.delayB).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolCL = (((1_f64 - blend) * interpolCL)
                + (self.aCL[((workingCL).wrapping_sub(
                    (if (workingCL > self.delayC) {
                        (self.delayC).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolDL = (((1_f64 - blend) * interpolDL)
                + (self.aDL[((workingDL).wrapping_sub(
                    (if (workingDL > self.delayD) {
                        (self.delayD).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolEL = (((1_f64 - blend) * interpolEL)
                + (self.aEL[((workingEL).wrapping_sub(
                    (if (workingEL > self.delayE) {
                        (self.delayE).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolFL = (((1_f64 - blend) * interpolFL)
                + (self.aFL[((workingFL).wrapping_sub(
                    (if (workingFL > self.delayF) {
                        (self.delayF).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolGL = (((1_f64 - blend) * interpolGL)
                + (self.aGL[((workingGL).wrapping_sub(
                    (if (workingGL > self.delayG) {
                        (self.delayG).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolHL = (((1_f64 - blend) * interpolHL)
                + (self.aHL[((workingHL).wrapping_sub(
                    (if (workingHL > self.delayH) {
                        (self.delayH).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolAR = (((1_f64 - blend) * interpolAR)
                + (self.aAR[((workingAR).wrapping_sub(
                    (if (workingAR > self.delayA) {
                        (self.delayA).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolBR = (((1_f64 - blend) * interpolBR)
                + (self.aBR[((workingBR).wrapping_sub(
                    (if (workingBR > self.delayB) {
                        (self.delayB).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolCR = (((1_f64 - blend) * interpolCR)
                + (self.aCR[((workingCR).wrapping_sub(
                    (if (workingCR > self.delayC) {
                        (self.delayC).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolDR = (((1_f64 - blend) * interpolDR)
                + (self.aDR[((workingDR).wrapping_sub(
                    (if (workingDR > self.delayD) {
                        (self.delayD).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolER = (((1_f64 - blend) * interpolER)
                + (self.aER[((workingER).wrapping_sub(
                    (if (workingER > self.delayE) {
                        (self.delayE).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolFR = (((1_f64 - blend) * interpolFR)
                + (self.aFR[((workingFR).wrapping_sub(
                    (if (workingFR > self.delayF) {
                        (self.delayF).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolGR = (((1_f64 - blend) * interpolGR)
                + (self.aGR[((workingGR).wrapping_sub(
                    (if (workingGR > self.delayG) {
                        (self.delayG).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolHR = (((1_f64 - blend) * interpolHR)
                + (self.aHR[((workingHR).wrapping_sub(
                    (if (workingHR > self.delayH) {
                        (self.delayH).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize]
                    * blend));
            interpolAL = ((interpolAL * (1_f64 - fabs(crossmod))) + (interpolEL * crossmod));
            interpolEL = ((interpolEL * (1_f64 - fabs(crossmod))) + (interpolAL * crossmod));
            interpolAR = ((interpolAR * (1_f64 - fabs(crossmod))) + (interpolER * crossmod));
            interpolER = ((interpolER * (1_f64 - fabs(crossmod))) + (interpolAR * crossmod));
            self.feedbackAL = ((interpolAL - ((interpolBL + interpolCL) + interpolDL)) * regen);
            self.feedbackBL = ((interpolBL - ((interpolAL + interpolCL) + interpolDL)) * regen);
            self.feedbackCL = ((interpolCL - ((interpolAL + interpolBL) + interpolDL)) * regen);
            self.feedbackDL = ((interpolDL - ((interpolAL + interpolBL) + interpolCL)) * regen);
            self.feedbackEL = ((interpolEL - ((interpolFL + interpolGL) + interpolHL)) * regen);
            self.feedbackFL = ((interpolFL - ((interpolEL + interpolGL) + interpolHL)) * regen);
            self.feedbackGL = ((interpolGL - ((interpolEL + interpolFL) + interpolHL)) * regen);
            self.feedbackHL = ((interpolHL - ((interpolEL + interpolFL) + interpolGL)) * regen);
            self.feedbackAR = ((interpolAR - ((interpolBR + interpolCR) + interpolDR)) * regen);
            self.feedbackBR = ((interpolBR - ((interpolAR + interpolCR) + interpolDR)) * regen);
            self.feedbackCR = ((interpolCR - ((interpolAR + interpolBR) + interpolDR)) * regen);
            self.feedbackDR = ((interpolDR - ((interpolAR + interpolBR) + interpolCR)) * regen);
            self.feedbackER = ((interpolER - ((interpolFR + interpolGR) + interpolHR)) * regen);
            self.feedbackFR = ((interpolFR - ((interpolER + interpolGR) + interpolHR)) * regen);
            self.feedbackGR = ((interpolGR - ((interpolER + interpolFR) + interpolHR)) * regen);
            self.feedbackHR = ((interpolHR - ((interpolER + interpolFR) + interpolGR)) * regen);
            inputSampleL = ((((((((interpolAL + interpolBL) + interpolCL) + interpolDL)
                + interpolEL)
                + interpolFL)
                + interpolGL)
                + interpolHL)
                / 8_f64);
            inputSampleR = ((((((((interpolAR + interpolBR) + interpolCR) + interpolDR)
                + interpolER)
                + interpolFR)
                + interpolGR)
                + interpolHR)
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
            if (wet != 1_f64) {
                inputSampleL += (drySampleL * (1_f64 - wet));
                inputSampleR += (drySampleR * (1_f64 - wet));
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
