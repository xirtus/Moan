// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows ToTape6: port of `libs/airwindows/src/{ToTape6.h, ToTape6.cpp, ToTape6Proc.cpp}` as shipped in Surge XT.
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

pub struct ToTape6 {
    pub base: AwBase,
    dL: Vec<f64>,
    dR: Vec<f64>,
    gcount: i32,
    rateof: f64,
    sweep: f64,
    nextmax: f64,
    iirMidRollerAL: f64,
    iirMidRollerBL: f64,
    iirHeadBumpAL: f64,
    iirHeadBumpBL: f64,
    iirMidRollerAR: f64,
    iirMidRollerBR: f64,
    iirHeadBumpAR: f64,
    iirHeadBumpBR: f64,
    biquadAL: [f64; 9],
    biquadBL: [f64; 9],
    biquadCL: [f64; 9],
    biquadDL: [f64; 9],
    biquadAR: [f64; 9],
    biquadBR: [f64; 9],
    biquadCR: [f64; 9],
    biquadDR: [f64; 9],
    flip: bool,
    lastSampleL: f64,
    lastSampleR: f64,
    fpd: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
}

impl ToTape6 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(ToTape6 {
            base: AwBase::new(6),
            dL: vec![0.0; 502],
            dR: vec![0.0; 502],
            gcount: 0,
            rateof: 0.0,
            sweep: 0.0,
            nextmax: 0.0,
            iirMidRollerAL: 0.0,
            iirMidRollerBL: 0.0,
            iirHeadBumpAL: 0.0,
            iirHeadBumpBL: 0.0,
            iirMidRollerAR: 0.0,
            iirMidRollerBR: 0.0,
            iirHeadBumpAR: 0.0,
            iirHeadBumpBR: 0.0,
            biquadAL: [0.0; 9],
            biquadBL: [0.0; 9],
            biquadCL: [0.0; 9],
            biquadDL: [0.0; 9],
            biquadAR: [0.0; 9],
            biquadBR: [0.0; 9],
            biquadCR: [0.0; 9],
            biquadDR: [0.0; 9],
            flip: false,
            lastSampleL: 0.0,
            lastSampleR: 0.0,
            fpd: 0,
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
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((0.5_f64) as f32);
        self.E = ((0.5_f64) as f32);
        self.F = ((1_f64) as f32);
        self.iirMidRollerAL = 0_f64;
        self.iirMidRollerBL = 0_f64;
        self.iirHeadBumpAL = 0_f64;
        self.iirHeadBumpBL = 0_f64;
        self.iirMidRollerAR = 0_f64;
        self.iirMidRollerBR = 0_f64;
        self.iirHeadBumpAR = 0_f64;
        self.iirHeadBumpBR = 0_f64;
        {
            let mut x: i32 = 0;
            while (x < 9) {
                self.biquadAL[(x) as usize] = 0_f64;
                self.biquadBL[(x) as usize] = 0_f64;
                self.biquadCL[(x) as usize] = 0_f64;
                self.biquadDL[(x) as usize] = 0_f64;
                self.biquadAR[(x) as usize] = 0_f64;
                self.biquadBR[(x) as usize] = 0_f64;
                self.biquadCR[(x) as usize] = 0_f64;
                self.biquadDR[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
            }
        }
        self.flip = false;
        {
            let mut temp: i32 = 0;
            while (temp < 501) {
                self.dL[(temp) as usize] = 0_f64;
                self.dR[(temp) as usize] = 0_f64;
                temp = temp.wrapping_add(1);
            }
        }
        self.gcount = 0;
        self.rateof = 0.5_f64;
        self.sweep = 3.1415926535897931_f64;
        self.nextmax = 0.5_f64;
        self.lastSampleL = 0_f64;
        self.lastSampleR = 0_f64;
        self.flip = (0 != 0);
        self.fpd = ((17) as u32);
    }
}

impl AirWin for ToTape6 {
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
                    vst_strncpy(text, "Input Gain");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Soften");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Head Bump");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Flutter");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Output Gain");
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
                        (((((if isExternal { extVal } else { self.A }) as f64) - 0.5_f64) * 24_f64)
                            as f32),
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
                        (((((if isExternal { extVal } else { self.E }) as f64) - 0.5_f64) * 24_f64)
                            as f32),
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

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        'sw1: {
            let __sw = index;
            match __sw {
                0 | 4 => {
                    (*f) = (((v / 24_f64) + 0.5_f64) as f32);
                    break 'sw1;
                }
                _ => {
                    (*f) = ((v / 100_f64) as f32);
                    break 'sw1;
                }
            }
        }
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return ((index == 0) || (index == 4));
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if ((index == 0) || (index == 4)) {
            vst_strncpy(text, "dB");
        } else {
            vst_strncpy(text, "%");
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
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut inputgain: f64 = pow(10_f64, (((((self.A) as f64) - 0.5_f64) * 24_f64) / 20_f64));
        let mut SoftenControl: f64 = pow(((self.B) as f64), ((2) as f64));
        let mut RollAmount: f64 =
            ((1_f64 - (SoftenControl * 0.45000000000000001_f64)) / overallscale);
        let mut HeadBumpControl: f64 = ((((self.C) as f64) * 0.25_f64) * inputgain);
        let mut HeadBumpFreq: f64 = (0.12_f64 / overallscale);
        self.biquadAL[0] = {
            let __t = {
                let __t = {
                    let __t = (0.0070000000000000001_f64 / overallscale);
                    self.biquadBR[0] = __t;
                    __t
                };
                self.biquadAR[0] = __t;
                __t
            };
            self.biquadBL[0] = __t;
            __t
        };
        self.biquadAL[1] = {
            let __t = {
                let __t = {
                    let __t = 8.9999999999999998E-4_f64;
                    self.biquadBR[1] = __t;
                    __t
                };
                self.biquadAR[1] = __t;
                __t
            };
            self.biquadBL[1] = __t;
            __t
        };
        let mut K: f64 = tan((3.1415926535897931_f64 * self.biquadBR[0]));
        let mut norm: f64 = (1_f64 / ((1_f64 + (K / self.biquadBR[1])) + (K * K)));
        self.biquadAL[2] = {
            let __t = {
                let __t = {
                    let __t = ((K / self.biquadBR[1]) * norm);
                    self.biquadBR[2] = __t;
                    __t
                };
                self.biquadAR[2] = __t;
                __t
            };
            self.biquadBL[2] = __t;
            __t
        };
        self.biquadAL[4] = {
            let __t = {
                let __t = {
                    let __t = (-self.biquadBR[2]);
                    self.biquadBR[4] = __t;
                    __t
                };
                self.biquadAR[4] = __t;
                __t
            };
            self.biquadBL[4] = __t;
            __t
        };
        self.biquadAL[5] = {
            let __t = {
                let __t = {
                    let __t = ((2_f64 * ((K * K) - 1_f64)) * norm);
                    self.biquadBR[5] = __t;
                    __t
                };
                self.biquadAR[5] = __t;
                __t
            };
            self.biquadBL[5] = __t;
            __t
        };
        self.biquadAL[6] = {
            let __t = {
                let __t = {
                    let __t = (((1_f64 - (K / self.biquadBR[1])) + (K * K)) * norm);
                    self.biquadBR[6] = __t;
                    __t
                };
                self.biquadAR[6] = __t;
                __t
            };
            self.biquadBL[6] = __t;
            __t
        };
        self.biquadCL[0] = {
            let __t = {
                let __t = {
                    let __t = (0.032000000000000001_f64 / overallscale);
                    self.biquadDR[0] = __t;
                    __t
                };
                self.biquadCR[0] = __t;
                __t
            };
            self.biquadDL[0] = __t;
            __t
        };
        self.biquadCL[1] = {
            let __t = {
                let __t = {
                    let __t = 6.9999999999999999E-4_f64;
                    self.biquadDR[1] = __t;
                    __t
                };
                self.biquadCR[1] = __t;
                __t
            };
            self.biquadDL[1] = __t;
            __t
        };
        K = tan((3.1415926535897931_f64 * self.biquadDR[0]));
        norm = (1_f64 / ((1_f64 + (K / self.biquadDR[1])) + (K * K)));
        self.biquadCL[2] = {
            let __t = {
                let __t = {
                    let __t = ((K / self.biquadDR[1]) * norm);
                    self.biquadDR[2] = __t;
                    __t
                };
                self.biquadCR[2] = __t;
                __t
            };
            self.biquadDL[2] = __t;
            __t
        };
        self.biquadCL[4] = {
            let __t = {
                let __t = {
                    let __t = (-self.biquadDR[2]);
                    self.biquadDR[4] = __t;
                    __t
                };
                self.biquadCR[4] = __t;
                __t
            };
            self.biquadDL[4] = __t;
            __t
        };
        self.biquadCL[5] = {
            let __t = {
                let __t = {
                    let __t = ((2_f64 * ((K * K) - 1_f64)) * norm);
                    self.biquadDR[5] = __t;
                    __t
                };
                self.biquadCR[5] = __t;
                __t
            };
            self.biquadDL[5] = __t;
            __t
        };
        self.biquadCL[6] = {
            let __t = {
                let __t = {
                    let __t = (((1_f64 - (K / self.biquadDR[1])) + (K * K)) * norm);
                    self.biquadDR[6] = __t;
                    __t
                };
                self.biquadCR[6] = __t;
                __t
            };
            self.biquadDL[6] = __t;
            __t
        };
        let mut depth: f64 =
            ((pow(((self.D) as f64), ((2) as f64)) * overallscale) * ((70) as f64));
        let mut fluttertrim: f64 =
            ((0.0023999999999999998_f64 * pow(((self.D) as f64), ((2) as f64))) / overallscale);
        let mut outputgain: f64 = pow(10_f64, (((((self.E) as f64) - 0.5_f64) * 24_f64) / 20_f64));
        let mut refclip: f64 = 0.98999999999999999_f64;
        let mut softness: f64 = 0.6180339887498949_f64;
        let mut wet: f64 = ((self.F) as f64);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            if (inputgain < 1_f64) {
                inputSampleL *= inputgain;
                inputSampleR *= inputgain;
            }
            let mut flutterrandy: f64 = (((self.fpd) as f64) / ((4294967295_u32) as f64));
            if ((self.gcount < 0) || (self.gcount > 499)) {
                self.gcount = 499;
            }
            self.dL[(self.gcount) as usize] = inputSampleL;
            self.dR[(self.gcount) as usize] = inputSampleR;
            let mut count: i32 = self.gcount;
            if (depth != 0_f64) {
                let mut offset: f64 =
                    (depth + ((depth * pow(self.rateof, ((2) as f64))) * sin(self.sweep)));
                count = (count).wrapping_add(((floor(offset)) as i32));
                inputSampleL = (self.dL
                    [((count).wrapping_sub((if (count > 499) { 500 } else { 0 }))) as usize]
                    * (((1) as f64) - (offset - floor(offset))));
                inputSampleR = (self.dR
                    [((count).wrapping_sub((if (count > 499) { 500 } else { 0 }))) as usize]
                    * (((1) as f64) - (offset - floor(offset))));
                inputSampleL += (self.dL[(((count).wrapping_add(1)).wrapping_sub(
                    (if ((count).wrapping_add(1) > 499) {
                        500
                    } else {
                        0
                    }),
                )) as usize]
                    * (offset - floor(offset)));
                inputSampleR += (self.dR[(((count).wrapping_add(1)).wrapping_sub(
                    (if ((count).wrapping_add(1) > 499) {
                        500
                    } else {
                        0
                    }),
                )) as usize]
                    * (offset - floor(offset)));
                self.rateof =
                    ((self.rateof * (1_f64 - fluttertrim)) + (self.nextmax * fluttertrim));
                self.sweep += (self.rateof * fluttertrim);
                if (self.sweep >= (3.1415926535897931_f64 * 2_f64)) {
                    self.sweep -= 3.1415926535897931_f64;
                    self.nextmax =
                        (0.23999999999999999_f64 + (flutterrandy * 0.73999999999999999_f64));
                }
            }
            self.gcount = self.gcount.wrapping_sub(1);
            let mut vibDrySampleL: f64 = inputSampleL;
            let mut vibDrySampleR: f64 = inputSampleR;
            let mut HighsSampleL: f64 = 0_f64;
            let mut HighsSampleR: f64 = 0_f64;
            let mut NonHighsSampleL: f64 = 0_f64;
            let mut NonHighsSampleR: f64 = 0_f64;
            let mut tempSample: f64 = 0.0;
            if self.flip {
                self.iirMidRollerAL =
                    ((self.iirMidRollerAL * (1_f64 - RollAmount)) + (inputSampleL * RollAmount));
                self.iirMidRollerAR =
                    ((self.iirMidRollerAR * (1_f64 - RollAmount)) + (inputSampleR * RollAmount));
                HighsSampleL = (inputSampleL - self.iirMidRollerAL);
                HighsSampleR = (inputSampleR - self.iirMidRollerAR);
                NonHighsSampleL = self.iirMidRollerAL;
                NonHighsSampleR = self.iirMidRollerAR;
                self.iirHeadBumpAL += (inputSampleL * 0.050000000000000003_f64);
                self.iirHeadBumpAR += (inputSampleR * 0.050000000000000003_f64);
                self.iirHeadBumpAL -= (((self.iirHeadBumpAL * self.iirHeadBumpAL)
                    * self.iirHeadBumpAL)
                    * HeadBumpFreq);
                self.iirHeadBumpAR -= (((self.iirHeadBumpAR * self.iirHeadBumpAR)
                    * self.iirHeadBumpAR)
                    * HeadBumpFreq);
                self.iirHeadBumpAL = sin(self.iirHeadBumpAL);
                self.iirHeadBumpAR = sin(self.iirHeadBumpAR);
                tempSample = ((self.iirHeadBumpAL * self.biquadAL[2]) + self.biquadAL[7]);
                self.biquadAL[7] = (((self.iirHeadBumpAL * self.biquadAL[3])
                    - (tempSample * self.biquadAL[5]))
                    + self.biquadAL[8]);
                self.biquadAL[8] =
                    ((self.iirHeadBumpAL * self.biquadAL[4]) - (tempSample * self.biquadAL[6]));
                self.iirHeadBumpAL = tempSample;
                if (self.iirHeadBumpAL > 1_f64) {
                    self.iirHeadBumpAL = 1_f64;
                }
                if (self.iirHeadBumpAL < (-1_f64)) {
                    self.iirHeadBumpAL = (-1_f64);
                }
                self.iirHeadBumpAL = asin(self.iirHeadBumpAL);
                tempSample = ((self.iirHeadBumpAR * self.biquadAR[2]) + self.biquadAR[7]);
                self.biquadAR[7] = (((self.iirHeadBumpAR * self.biquadAR[3])
                    - (tempSample * self.biquadAR[5]))
                    + self.biquadAR[8]);
                self.biquadAR[8] =
                    ((self.iirHeadBumpAR * self.biquadAR[4]) - (tempSample * self.biquadAR[6]));
                self.iirHeadBumpAR = tempSample;
                if (self.iirHeadBumpAR > 1_f64) {
                    self.iirHeadBumpAR = 1_f64;
                }
                if (self.iirHeadBumpAR < (-1_f64)) {
                    self.iirHeadBumpAR = (-1_f64);
                }
                self.iirHeadBumpAR = asin(self.iirHeadBumpAR);
                inputSampleL = sin(inputSampleL);
                tempSample = ((inputSampleL * self.biquadCL[2]) + self.biquadCL[7]);
                self.biquadCL[7] = (((inputSampleL * self.biquadCL[3])
                    - (tempSample * self.biquadCL[5]))
                    + self.biquadCL[8]);
                self.biquadCL[8] =
                    ((inputSampleL * self.biquadCL[4]) - (tempSample * self.biquadCL[6]));
                inputSampleL = tempSample;
                if (inputSampleL > 1_f64) {
                    inputSampleL = 1_f64;
                }
                if (inputSampleL < (-1_f64)) {
                    inputSampleL = (-1_f64);
                }
                inputSampleL = asin(inputSampleL);
                inputSampleR = sin(inputSampleR);
                tempSample = ((inputSampleR * self.biquadCR[2]) + self.biquadCR[7]);
                self.biquadCR[7] = (((inputSampleR * self.biquadCR[3])
                    - (tempSample * self.biquadCR[5]))
                    + self.biquadCR[8]);
                self.biquadCR[8] =
                    ((inputSampleR * self.biquadCR[4]) - (tempSample * self.biquadCR[6]));
                inputSampleR = tempSample;
                if (inputSampleR > 1_f64) {
                    inputSampleR = 1_f64;
                }
                if (inputSampleR < (-1_f64)) {
                    inputSampleR = (-1_f64);
                }
                inputSampleR = asin(inputSampleR);
            } else {
                self.iirMidRollerBL =
                    ((self.iirMidRollerBL * (1_f64 - RollAmount)) + (inputSampleL * RollAmount));
                self.iirMidRollerBR =
                    ((self.iirMidRollerBR * (1_f64 - RollAmount)) + (inputSampleR * RollAmount));
                HighsSampleL = (inputSampleL - self.iirMidRollerBL);
                HighsSampleR = (inputSampleR - self.iirMidRollerBR);
                NonHighsSampleL = self.iirMidRollerBL;
                NonHighsSampleR = self.iirMidRollerBR;
                self.iirHeadBumpBL += (inputSampleL * 0.050000000000000003_f64);
                self.iirHeadBumpBR += (inputSampleR * 0.050000000000000003_f64);
                self.iirHeadBumpBL -= (((self.iirHeadBumpBL * self.iirHeadBumpBL)
                    * self.iirHeadBumpBL)
                    * HeadBumpFreq);
                self.iirHeadBumpBR -= (((self.iirHeadBumpBR * self.iirHeadBumpBR)
                    * self.iirHeadBumpBR)
                    * HeadBumpFreq);
                self.iirHeadBumpBL = sin(self.iirHeadBumpBL);
                self.iirHeadBumpBR = sin(self.iirHeadBumpBR);
                tempSample = ((self.iirHeadBumpBL * self.biquadBL[2]) + self.biquadBL[7]);
                self.biquadBL[7] = (((self.iirHeadBumpBL * self.biquadBL[3])
                    - (tempSample * self.biquadBL[5]))
                    + self.biquadBL[8]);
                self.biquadBL[8] =
                    ((self.iirHeadBumpBL * self.biquadBL[4]) - (tempSample * self.biquadBL[6]));
                self.iirHeadBumpBL = tempSample;
                if (self.iirHeadBumpBL > 1_f64) {
                    self.iirHeadBumpBL = 1_f64;
                }
                if (self.iirHeadBumpBL < (-1_f64)) {
                    self.iirHeadBumpBL = (-1_f64);
                }
                self.iirHeadBumpBL = asin(self.iirHeadBumpBL);
                tempSample = ((self.iirHeadBumpBR * self.biquadBR[2]) + self.biquadBR[7]);
                self.biquadBR[7] = (((self.iirHeadBumpBR * self.biquadBR[3])
                    - (tempSample * self.biquadBR[5]))
                    + self.biquadBR[8]);
                self.biquadBR[8] =
                    ((self.iirHeadBumpBR * self.biquadBR[4]) - (tempSample * self.biquadBR[6]));
                self.iirHeadBumpBR = tempSample;
                if (self.iirHeadBumpBR > 1_f64) {
                    self.iirHeadBumpBR = 1_f64;
                }
                if (self.iirHeadBumpBR < (-1_f64)) {
                    self.iirHeadBumpBR = (-1_f64);
                }
                self.iirHeadBumpBR = asin(self.iirHeadBumpBR);
                inputSampleL = sin(inputSampleL);
                tempSample = ((inputSampleL * self.biquadDL[2]) + self.biquadDL[7]);
                self.biquadDL[7] = (((inputSampleL * self.biquadDL[3])
                    - (tempSample * self.biquadDL[5]))
                    + self.biquadDL[8]);
                self.biquadDL[8] =
                    ((inputSampleL * self.biquadDL[4]) - (tempSample * self.biquadDL[6]));
                inputSampleL = tempSample;
                if (inputSampleL > 1_f64) {
                    inputSampleL = 1_f64;
                }
                if (inputSampleL < (-1_f64)) {
                    inputSampleL = (-1_f64);
                }
                inputSampleL = asin(inputSampleL);
                inputSampleR = sin(inputSampleR);
                tempSample = ((inputSampleR * self.biquadDR[2]) + self.biquadDR[7]);
                self.biquadDR[7] = (((inputSampleR * self.biquadDR[3])
                    - (tempSample * self.biquadDR[5]))
                    + self.biquadDR[8]);
                self.biquadDR[8] =
                    ((inputSampleR * self.biquadDR[4]) - (tempSample * self.biquadDR[6]));
                inputSampleR = tempSample;
                if (inputSampleR > 1_f64) {
                    inputSampleR = 1_f64;
                }
                if (inputSampleR < (-1_f64)) {
                    inputSampleR = (-1_f64);
                }
                inputSampleR = asin(inputSampleR);
            }
            self.flip = (!self.flip);
            let mut groundSampleL: f64 = (vibDrySampleL - inputSampleL);
            let mut groundSampleR: f64 = (vibDrySampleR - inputSampleR);
            if (inputgain > 1_f64) {
                inputSampleL *= inputgain;
                inputSampleR *= inputgain;
            }
            let mut applySoften: f64 = (fabs(HighsSampleL) * 1.5707963300000001_f64);
            if (applySoften > 1.5707963300000001_f64) {
                applySoften = 1.5707963300000001_f64;
            }
            applySoften = (((1) as f64) - cos(applySoften));
            if (HighsSampleL > ((0) as f64)) {
                inputSampleL -= applySoften;
            }
            if (HighsSampleL < ((0) as f64)) {
                inputSampleL += applySoften;
            }
            applySoften = (fabs(HighsSampleR) * 1.5707963300000001_f64);
            if (applySoften > 1.5707963300000001_f64) {
                applySoften = 1.5707963300000001_f64;
            }
            applySoften = (((1) as f64) - cos(applySoften));
            if (HighsSampleR > ((0) as f64)) {
                inputSampleR -= applySoften;
            }
            if (HighsSampleR < ((0) as f64)) {
                inputSampleR += applySoften;
            }
            let mut suppress: f64 = ((1_f64 - fabs(inputSampleL)) * 1.2999999999999999E-4_f64);
            if (self.iirHeadBumpAL > suppress) {
                self.iirHeadBumpAL -= suppress;
            }
            if (self.iirHeadBumpAL < (-suppress)) {
                self.iirHeadBumpAL += suppress;
            }
            if (self.iirHeadBumpBL > suppress) {
                self.iirHeadBumpBL -= suppress;
            }
            if (self.iirHeadBumpBL < (-suppress)) {
                self.iirHeadBumpBL += suppress;
            }
            suppress = ((1_f64 - fabs(inputSampleR)) * 1.2999999999999999E-4_f64);
            if (self.iirHeadBumpAR > suppress) {
                self.iirHeadBumpAR -= suppress;
            }
            if (self.iirHeadBumpAR < (-suppress)) {
                self.iirHeadBumpAR += suppress;
            }
            if (self.iirHeadBumpBR > suppress) {
                self.iirHeadBumpBR -= suppress;
            }
            if (self.iirHeadBumpBR < (-suppress)) {
                self.iirHeadBumpBR += suppress;
            }
            inputSampleL += ((self.iirHeadBumpAL + self.iirHeadBumpBL) * HeadBumpControl);
            inputSampleR += ((self.iirHeadBumpAR + self.iirHeadBumpBR) * HeadBumpControl);
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            }
            let mut mojo: f64 = 0.0;
            mojo = pow(fabs(inputSampleL), 0.25_f64);
            if (mojo > 0_f64) {
                inputSampleL =
                    (sin((((inputSampleL * mojo) * 3.1415926535897931_f64) * 0.5_f64)) / mojo);
            }
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            }
            mojo = pow(fabs(inputSampleR), 0.25_f64);
            if (mojo > 0_f64) {
                inputSampleR =
                    (sin((((inputSampleR * mojo) * 3.1415926535897931_f64) * 0.5_f64)) / mojo);
            }
            inputSampleL += groundSampleL;
            inputSampleR += groundSampleR;
            if (outputgain != 1_f64) {
                inputSampleL *= outputgain;
                inputSampleR *= outputgain;
            }
            if (self.lastSampleL >= refclip) {
                if (inputSampleL < refclip) {
                    self.lastSampleL = ((refclip * softness) + (inputSampleL * (1_f64 - softness)));
                } else {
                    self.lastSampleL = refclip;
                }
            }
            if (self.lastSampleL <= (-refclip)) {
                if (inputSampleL > (-refclip)) {
                    self.lastSampleL =
                        (((-refclip) * softness) + (inputSampleL * (1_f64 - softness)));
                } else {
                    self.lastSampleL = (-refclip);
                }
            }
            if (inputSampleL > refclip) {
                if (self.lastSampleL < refclip) {
                    inputSampleL = ((refclip * softness) + (self.lastSampleL * (1_f64 - softness)));
                } else {
                    inputSampleL = refclip;
                }
            }
            if (inputSampleL < (-refclip)) {
                if (self.lastSampleL > (-refclip)) {
                    inputSampleL =
                        (((-refclip) * softness) + (self.lastSampleL * (1_f64 - softness)));
                } else {
                    inputSampleL = (-refclip);
                }
            }
            self.lastSampleL = inputSampleL;
            if (self.lastSampleR >= refclip) {
                if (inputSampleR < refclip) {
                    self.lastSampleR = ((refclip * softness) + (inputSampleR * (1_f64 - softness)));
                } else {
                    self.lastSampleR = refclip;
                }
            }
            if (self.lastSampleR <= (-refclip)) {
                if (inputSampleR > (-refclip)) {
                    self.lastSampleR =
                        (((-refclip) * softness) + (inputSampleR * (1_f64 - softness)));
                } else {
                    self.lastSampleR = (-refclip);
                }
            }
            if (inputSampleR > refclip) {
                if (self.lastSampleR < refclip) {
                    inputSampleR = ((refclip * softness) + (self.lastSampleR * (1_f64 - softness)));
                } else {
                    inputSampleR = refclip;
                }
            }
            if (inputSampleR < (-refclip)) {
                if (self.lastSampleR > (-refclip)) {
                    inputSampleR =
                        (((-refclip) * softness) + (self.lastSampleR * (1_f64 - softness)));
                } else {
                    inputSampleR = (-refclip);
                }
            }
            self.lastSampleR = inputSampleR;
            if (inputSampleL > refclip) {
                inputSampleL = refclip;
            }
            if (inputSampleL < (-refclip)) {
                inputSampleL = (-refclip);
            }
            if (inputSampleR > refclip) {
                inputSampleR = refclip;
            }
            if (inputSampleR < (-refclip)) {
                inputSampleR = (-refclip);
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
