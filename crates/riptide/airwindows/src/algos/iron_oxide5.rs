// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows IronOxide5: port of `libs/airwindows/src/{IronOxide5.h, IronOxide5.cpp, IronOxide5Proc.cpp}` as shipped in Surge XT.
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

pub struct IronOxide5 {
    pub base: AwBase,
    iirSamplehAL: f64,
    iirSamplehBL: f64,
    iirSampleAL: f64,
    iirSampleBL: f64,
    dL: Vec<f64>,
    fastIIRAL: f64,
    fastIIRBL: f64,
    slowIIRAL: f64,
    slowIIRBL: f64,
    fastIIHAL: f64,
    fastIIHBL: f64,
    slowIIHAL: f64,
    slowIIHBL: f64,
    prevInputSampleL: f64,
    iirSamplehAR: f64,
    iirSamplehBR: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    dR: Vec<f64>,
    fastIIRAR: f64,
    fastIIRBR: f64,
    slowIIRAR: f64,
    slowIIRBR: f64,
    fastIIHAR: f64,
    fastIIHBR: f64,
    slowIIHAR: f64,
    slowIIHBR: f64,
    prevInputSampleR: f64,
    gcount: i32,
    flip: bool,
    flL: [f64; 100],
    flR: [f64; 100],
    fstoredcount: i32,
    rateof: f64,
    sweep: f64,
    nextmax: f64,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
    G: f32,
}

impl IronOxide5 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(IronOxide5 {
            base: AwBase::new(7),
            iirSamplehAL: 0.0,
            iirSamplehBL: 0.0,
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            dL: vec![0.0; 264],
            fastIIRAL: 0.0,
            fastIIRBL: 0.0,
            slowIIRAL: 0.0,
            slowIIRBL: 0.0,
            fastIIHAL: 0.0,
            fastIIHBL: 0.0,
            slowIIHAL: 0.0,
            slowIIHBL: 0.0,
            prevInputSampleL: 0.0,
            iirSamplehAR: 0.0,
            iirSamplehBR: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            dR: vec![0.0; 264],
            fastIIRAR: 0.0,
            fastIIRBR: 0.0,
            slowIIRAR: 0.0,
            slowIIRBR: 0.0,
            fastIIHAR: 0.0,
            fastIIHBR: 0.0,
            slowIIHAR: 0.0,
            slowIIHBR: 0.0,
            prevInputSampleR: 0.0,
            gcount: 0,
            flip: false,
            flL: [0.0; 100],
            flR: [0.0; 100],
            fstoredcount: 0,
            rateof: 0.0,
            sweep: 0.0,
            nextmax: 0.0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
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
        self.A = ((0.5_f64) as f32);
        self.B = ((0.56234132519034896_f64) as f32);
        self.C = ((0.56234132519034896_f64) as f32);
        self.D = ((0.5_f64) as f32);
        self.E = ((0.5_f64) as f32);
        self.F = ((0.5_f64) as f32);
        self.G = ((1_f64) as f32);
        {
            let mut temp: i32 = 0;
            while (temp < 263) {
                self.dL[(temp) as usize] = 0_f64;
                self.dR[(temp) as usize] = 0_f64;
                temp = temp.wrapping_add(1);
            }
        }
        self.gcount = 0;
        self.fastIIRAL = {
            let __t = {
                let __t = {
                    let __t = 0_f64;
                    self.slowIIRBL = __t;
                    __t
                };
                self.slowIIRAL = __t;
                __t
            };
            self.fastIIRBL = __t;
            __t
        };
        self.fastIIHAL = {
            let __t = {
                let __t = {
                    let __t = 0_f64;
                    self.slowIIHBL = __t;
                    __t
                };
                self.slowIIHAL = __t;
                __t
            };
            self.fastIIHBL = __t;
            __t
        };
        self.iirSamplehAL = {
            let __t = 0_f64;
            self.iirSamplehBL = __t;
            __t
        };
        self.iirSampleAL = {
            let __t = 0_f64;
            self.iirSampleBL = __t;
            __t
        };
        self.prevInputSampleL = 0_f64;
        self.fastIIRAR = {
            let __t = {
                let __t = {
                    let __t = 0_f64;
                    self.slowIIRBR = __t;
                    __t
                };
                self.slowIIRAR = __t;
                __t
            };
            self.fastIIRBR = __t;
            __t
        };
        self.fastIIHAR = {
            let __t = {
                let __t = {
                    let __t = 0_f64;
                    self.slowIIHBR = __t;
                    __t
                };
                self.slowIIHAR = __t;
                __t
            };
            self.fastIIHBR = __t;
            __t
        };
        self.iirSamplehAR = {
            let __t = 0_f64;
            self.iirSamplehBR = __t;
            __t
        };
        self.iirSampleAR = {
            let __t = 0_f64;
            self.iirSampleBR = __t;
            __t
        };
        self.prevInputSampleR = 0_f64;
        self.flip = false;
        {
            let mut temp: i32 = 0;
            while (temp < 99) {
                self.flL[(temp) as usize] = 0_f64;
                self.flR[(temp) as usize] = 0_f64;
                temp = temp.wrapping_add(1);
            }
        }
        self.fstoredcount = 0;
        self.sweep = 0_f64;
        self.rateof = 0.5_f64;
        self.nextmax = 0.5_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for IronOxide5 {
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
                    vst_strncpy(text, "Input Gain");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Tape High");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Tape Low");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Flutter");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Noise");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "Output Gain");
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
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2 | 3 | 4 | 5 | 6);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                self.base.float2string(
                    (((((if isExternal { extVal } else { self.A }) as f64) * 36_f64) - 18_f64)
                        as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                {
                    let mut val: f32 = (if isExternal { extVal } else { self.B });
                    self.base.float2string(
                        ((((((val * val) * (val * val)) as f64) * 148.5_f64) + 1.5_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                {
                    let mut val: f32 = (if isExternal { extVal } else { self.C });
                    self.base.float2string(
                        ((((((val * val) * (val * val)) as f64) * 148.5_f64) + 1.5_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 3) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.D }) as f64) * 100_f64) as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 4) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.E }) as f64) * 100_f64) as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 5) {
                __ft = true;
                self.base.float2string(
                    (((((if isExternal { extVal } else { self.F }) as f64) * 36_f64) - 18_f64)
                        as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 6) {
                __ft = true;
                self.base.float2string(
                    ((((((if isExternal { extVal } else { self.G }) as f64) * 2_f64) - 1_f64)
                        * 100_f64) as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || !__any {
                __ft = true;
                break 'sw1;
            }
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f32 = ((atof(str)) as f32);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2 | 3 | 4 | 5 | 6);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    (*f) = (((((v) as f64) + 18_f64) / 36_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                {
                    (*f) = ((pow(((((v) as f64) - 1.5_f64) / 148.5_f64), 0.25_f64)) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                {
                    (*f) = ((pow(((((v) as f64) - 1.5_f64) / 148.5_f64), 0.25_f64)) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 3 | 4) {
                __ft = true;
                {
                    (*f) = ((((v) as f64) / 100_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 5) {
                __ft = true;
                {
                    (*f) = (((((v) as f64) + 18_f64) / 36_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 6) {
                __ft = true;
                {
                    (*f) = (((((v) as f64) + 100_f64) / 200_f64) as f32);
                    break 'sw1;
                }
            }
        }
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return (((index == 0) || (index == 5)) || (index == 6));
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "ips");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "ips");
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
                5 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                6 => {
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
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut inputgain: f64 = pow(10_f64, (((((self.A) as f64) * 36_f64) - 18_f64) / 20_f64));
        let mut outputgain: f64 = pow(10_f64, (((((self.F) as f64) * 36_f64) - 18_f64) / 20_f64));
        let mut ips: f64 = ((((((self.B * self.B) * (self.B * self.B)) as f64) * 148.5_f64)
            + 1.5_f64)
            * 1.1000000000000001_f64);
        if ((ips < ((1) as f64)) || (ips > ((200) as f64))) {
            ips = 33_f64;
        }
        let mut tempRandy: f64 = (0.040000000000000001_f64 + (0.11_f64 / sqrt(ips)));
        let mut randy: f64 = 0.0;
        let mut lps: f64 = ((((((self.C * self.C) * (self.C * self.C)) as f64) * 148.5_f64)
            + 1.5_f64)
            * 1.1000000000000001_f64);
        if ((lps < ((1) as f64)) || (lps > ((200) as f64))) {
            lps = 33_f64;
        }
        let mut iirAmount: f64 = (lps / 430_f64);
        let mut bridgerectifierL: f64 = 0.0;
        let mut bridgerectifierR: f64 = 0.0;
        let mut fastTaper: f64 = (ips / 15_f64);
        let mut slowTaper: f64 = (2_f64 / (lps * lps));
        let mut lowspeedscale: f64 = (5_f64 / ips);
        let mut count: i32 = 0;
        let mut flutcount: i32 = 0;
        let mut flutterrandy: f64 = 0.0;
        let mut temp: f64 = 0.0;
        let mut depth: f64 = (pow(((self.D) as f64), ((2) as f64)) * overallscale);
        let mut fluttertrim: f64 = (0.0058100000000000001_f64 / overallscale);
        let mut sweeptrim: f64 = ((5.0000000000000001E-4_f64 * depth) / overallscale);
        let mut offset: f64 = 0.0;
        let mut flooroffset: f64 = 0.0;
        let mut tupi: f64 = (3.1415926535897931_f64 * 2_f64);
        let mut newrate: f64 = (0.0060000000000000001_f64 / overallscale);
        let mut oldrate: f64 = (1_f64 - newrate);
        if (overallscale == ((0) as f64)) {
            fastTaper += 1_f64;
            slowTaper += 1_f64;
        } else {
            iirAmount /= overallscale;
            lowspeedscale *= overallscale;
            fastTaper = (1_f64 + (fastTaper / overallscale));
            slowTaper = (1_f64 + (slowTaper / overallscale));
        }
        let mut noise: f64 = (((self.E) as f64) * 0.5_f64);
        let mut invdrywet: f64 = ((((self.G) as f64) * 2_f64) - 1_f64);
        let mut dry: f64 = 1_f64;
        if (invdrywet > 0_f64) {
            dry -= invdrywet;
        }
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
            flutterrandy = (((self.base.rand()) as f64) / ((2147483647) as f64));
            if ((self.fstoredcount < 0) || (self.fstoredcount > 30)) {
                self.fstoredcount = 30;
            }
            flutcount = self.fstoredcount;
            self.flL[((flutcount).wrapping_add(31)) as usize] = {
                let __t = inputSampleL;
                self.flL[(flutcount) as usize] = __t;
                __t
            };
            self.flR[((flutcount).wrapping_add(31)) as usize] = {
                let __t = inputSampleR;
                self.flR[(flutcount) as usize] = __t;
                __t
            };
            offset = ((1_f64 + sin(self.sweep)) * depth);
            flooroffset = (offset - floor(offset));
            flutcount = (flutcount).wrapping_add(((floor(offset)) as i32));
            bridgerectifierL = (self.flL[(flutcount) as usize] * (((1) as f64) - flooroffset));
            bridgerectifierR = (self.flR[(flutcount) as usize] * (((1) as f64) - flooroffset));
            bridgerectifierL += (self.flL[((flutcount).wrapping_add(1)) as usize] * flooroffset);
            bridgerectifierR += (self.flR[((flutcount).wrapping_add(1)) as usize] * flooroffset);
            self.rateof = ((self.nextmax * newrate) + (self.rateof * oldrate));
            self.sweep += (self.rateof * fluttertrim);
            self.sweep += (self.sweep * sweeptrim);
            if (self.sweep >= tupi) {
                self.sweep = 0_f64;
                self.nextmax = (0.02_f64 + (flutterrandy * 0.97999999999999998_f64));
            }
            self.fstoredcount = self.fstoredcount.wrapping_sub(1);
            inputSampleL = bridgerectifierL;
            inputSampleR = bridgerectifierR;
            if self.flip {
                self.iirSampleAL =
                    ((self.iirSampleAL * (((1) as f64) - iirAmount)) + (inputSampleL * iirAmount));
                self.iirSampleAR =
                    ((self.iirSampleAR * (((1) as f64) - iirAmount)) + (inputSampleR * iirAmount));
                inputSampleL -= self.iirSampleAL;
                inputSampleR -= self.iirSampleAR;
            } else {
                self.iirSampleBL =
                    ((self.iirSampleBL * (((1) as f64) - iirAmount)) + (inputSampleL * iirAmount));
                self.iirSampleBR =
                    ((self.iirSampleBR * (((1) as f64) - iirAmount)) + (inputSampleR * iirAmount));
                inputSampleL -= self.iirSampleBL;
                inputSampleR -= self.iirSampleBR;
            }
            inputSampleL *= inputgain;
            inputSampleR *= inputgain;
            bridgerectifierL = fabs(inputSampleL);
            if (bridgerectifierL > 1.5707963300000001_f64) {
                bridgerectifierL = 1.5707963300000001_f64;
            }
            bridgerectifierL = sin(bridgerectifierL);
            if (inputSampleL > 0_f64) {
                inputSampleL = bridgerectifierL;
            } else {
                inputSampleL = (-bridgerectifierL);
            }
            bridgerectifierR = fabs(inputSampleR);
            if (bridgerectifierR > 1.5707963300000001_f64) {
                bridgerectifierR = 1.5707963300000001_f64;
            }
            bridgerectifierR = sin(bridgerectifierR);
            if (inputSampleR > 0_f64) {
                inputSampleR = bridgerectifierR;
            } else {
                inputSampleR = (-bridgerectifierR);
            }
            if ((self.gcount < 0) || (self.gcount > 131)) {
                self.gcount = 131;
            }
            count = self.gcount;
            self.dL[((count).wrapping_add(131)) as usize] = {
                let __t = inputSampleL;
                self.dL[(count) as usize] = __t;
                __t
            };
            self.dR[((count).wrapping_add(131)) as usize] = {
                let __t = inputSampleR;
                self.dR[(count) as usize] = __t;
                __t
            };
            if self.flip {
                self.fastIIRAL = (self.fastIIRAL / fastTaper);
                self.slowIIRAL = (self.slowIIRAL / slowTaper);
                self.fastIIRAL += self.dL[(count) as usize];
                self.fastIIRAR = (self.fastIIRAR / fastTaper);
                self.slowIIRAR = (self.slowIIRAR / slowTaper);
                self.fastIIRAR += self.dR[(count) as usize];
                count = (count).wrapping_add(3);
                temp = self.dL[((count).wrapping_add(127)) as usize];
                temp += self.dL[((count).wrapping_add(113)) as usize];
                temp += self.dL[((count).wrapping_add(109)) as usize];
                temp += self.dL[((count).wrapping_add(107)) as usize];
                temp += self.dL[((count).wrapping_add(103)) as usize];
                temp += self.dL[((count).wrapping_add(101)) as usize];
                temp += self.dL[((count).wrapping_add(97)) as usize];
                temp += self.dL[((count).wrapping_add(89)) as usize];
                temp += self.dL[((count).wrapping_add(83)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(79)) as usize];
                temp += self.dL[((count).wrapping_add(73)) as usize];
                temp += self.dL[((count).wrapping_add(71)) as usize];
                temp += self.dL[((count).wrapping_add(67)) as usize];
                temp += self.dL[((count).wrapping_add(61)) as usize];
                temp += self.dL[((count).wrapping_add(59)) as usize];
                temp += self.dL[((count).wrapping_add(53)) as usize];
                temp += self.dL[((count).wrapping_add(47)) as usize];
                temp += self.dL[((count).wrapping_add(43)) as usize];
                temp += self.dL[((count).wrapping_add(41)) as usize];
                temp += self.dL[((count).wrapping_add(37)) as usize];
                temp += self.dL[((count).wrapping_add(31)) as usize];
                temp += self.dL[((count).wrapping_add(29)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(23)) as usize];
                temp += self.dL[((count).wrapping_add(19)) as usize];
                temp += self.dL[((count).wrapping_add(17)) as usize];
                temp += self.dL[((count).wrapping_add(13)) as usize];
                temp += self.dL[((count).wrapping_add(11)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(7)) as usize];
                temp += self.dL[((count).wrapping_add(5)) as usize];
                temp += self.dL[((count).wrapping_add(3)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(2)) as usize];
                temp += self.dL[((count).wrapping_add(1)) as usize];
                self.slowIIRAL += (temp / ((128) as f64));
                temp = self.dR[((count).wrapping_add(127)) as usize];
                temp += self.dR[((count).wrapping_add(113)) as usize];
                temp += self.dR[((count).wrapping_add(109)) as usize];
                temp += self.dR[((count).wrapping_add(107)) as usize];
                temp += self.dR[((count).wrapping_add(103)) as usize];
                temp += self.dR[((count).wrapping_add(101)) as usize];
                temp += self.dR[((count).wrapping_add(97)) as usize];
                temp += self.dR[((count).wrapping_add(89)) as usize];
                temp += self.dR[((count).wrapping_add(83)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(79)) as usize];
                temp += self.dR[((count).wrapping_add(73)) as usize];
                temp += self.dR[((count).wrapping_add(71)) as usize];
                temp += self.dR[((count).wrapping_add(67)) as usize];
                temp += self.dR[((count).wrapping_add(61)) as usize];
                temp += self.dR[((count).wrapping_add(59)) as usize];
                temp += self.dR[((count).wrapping_add(53)) as usize];
                temp += self.dR[((count).wrapping_add(47)) as usize];
                temp += self.dR[((count).wrapping_add(43)) as usize];
                temp += self.dR[((count).wrapping_add(41)) as usize];
                temp += self.dR[((count).wrapping_add(37)) as usize];
                temp += self.dR[((count).wrapping_add(31)) as usize];
                temp += self.dR[((count).wrapping_add(29)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(23)) as usize];
                temp += self.dR[((count).wrapping_add(19)) as usize];
                temp += self.dR[((count).wrapping_add(17)) as usize];
                temp += self.dR[((count).wrapping_add(13)) as usize];
                temp += self.dR[((count).wrapping_add(11)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(7)) as usize];
                temp += self.dR[((count).wrapping_add(5)) as usize];
                temp += self.dR[((count).wrapping_add(3)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(2)) as usize];
                temp += self.dR[((count).wrapping_add(1)) as usize];
                self.slowIIRAR += (temp / ((128) as f64));
                inputSampleL = (self.fastIIRAL - (self.slowIIRAL / slowTaper));
                inputSampleR = (self.fastIIRAR - (self.slowIIRAR / slowTaper));
            } else {
                self.fastIIRBL = (self.fastIIRBL / fastTaper);
                self.slowIIRBL = (self.slowIIRBL / slowTaper);
                self.fastIIRBL += self.dL[(count) as usize];
                self.fastIIRBR = (self.fastIIRBR / fastTaper);
                self.slowIIRBR = (self.slowIIRBR / slowTaper);
                self.fastIIRBR += self.dR[(count) as usize];
                count = (count).wrapping_add(3);
                temp = self.dL[((count).wrapping_add(127)) as usize];
                temp += self.dL[((count).wrapping_add(113)) as usize];
                temp += self.dL[((count).wrapping_add(109)) as usize];
                temp += self.dL[((count).wrapping_add(107)) as usize];
                temp += self.dL[((count).wrapping_add(103)) as usize];
                temp += self.dL[((count).wrapping_add(101)) as usize];
                temp += self.dL[((count).wrapping_add(97)) as usize];
                temp += self.dL[((count).wrapping_add(89)) as usize];
                temp += self.dL[((count).wrapping_add(83)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(79)) as usize];
                temp += self.dL[((count).wrapping_add(73)) as usize];
                temp += self.dL[((count).wrapping_add(71)) as usize];
                temp += self.dL[((count).wrapping_add(67)) as usize];
                temp += self.dL[((count).wrapping_add(61)) as usize];
                temp += self.dL[((count).wrapping_add(59)) as usize];
                temp += self.dL[((count).wrapping_add(53)) as usize];
                temp += self.dL[((count).wrapping_add(47)) as usize];
                temp += self.dL[((count).wrapping_add(43)) as usize];
                temp += self.dL[((count).wrapping_add(41)) as usize];
                temp += self.dL[((count).wrapping_add(37)) as usize];
                temp += self.dL[((count).wrapping_add(31)) as usize];
                temp += self.dL[((count).wrapping_add(29)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(23)) as usize];
                temp += self.dL[((count).wrapping_add(19)) as usize];
                temp += self.dL[((count).wrapping_add(17)) as usize];
                temp += self.dL[((count).wrapping_add(13)) as usize];
                temp += self.dL[((count).wrapping_add(11)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(7)) as usize];
                temp += self.dL[((count).wrapping_add(5)) as usize];
                temp += self.dL[((count).wrapping_add(3)) as usize];
                temp /= ((2) as f64);
                temp += self.dL[((count).wrapping_add(2)) as usize];
                temp += self.dL[((count).wrapping_add(1)) as usize];
                self.slowIIRBL += (temp / ((128) as f64));
                temp = self.dR[((count).wrapping_add(127)) as usize];
                temp += self.dR[((count).wrapping_add(113)) as usize];
                temp += self.dR[((count).wrapping_add(109)) as usize];
                temp += self.dR[((count).wrapping_add(107)) as usize];
                temp += self.dR[((count).wrapping_add(103)) as usize];
                temp += self.dR[((count).wrapping_add(101)) as usize];
                temp += self.dR[((count).wrapping_add(97)) as usize];
                temp += self.dR[((count).wrapping_add(89)) as usize];
                temp += self.dR[((count).wrapping_add(83)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(79)) as usize];
                temp += self.dR[((count).wrapping_add(73)) as usize];
                temp += self.dR[((count).wrapping_add(71)) as usize];
                temp += self.dR[((count).wrapping_add(67)) as usize];
                temp += self.dR[((count).wrapping_add(61)) as usize];
                temp += self.dR[((count).wrapping_add(59)) as usize];
                temp += self.dR[((count).wrapping_add(53)) as usize];
                temp += self.dR[((count).wrapping_add(47)) as usize];
                temp += self.dR[((count).wrapping_add(43)) as usize];
                temp += self.dR[((count).wrapping_add(41)) as usize];
                temp += self.dR[((count).wrapping_add(37)) as usize];
                temp += self.dR[((count).wrapping_add(31)) as usize];
                temp += self.dR[((count).wrapping_add(29)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(23)) as usize];
                temp += self.dR[((count).wrapping_add(19)) as usize];
                temp += self.dR[((count).wrapping_add(17)) as usize];
                temp += self.dR[((count).wrapping_add(13)) as usize];
                temp += self.dR[((count).wrapping_add(11)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(7)) as usize];
                temp += self.dR[((count).wrapping_add(5)) as usize];
                temp += self.dR[((count).wrapping_add(3)) as usize];
                temp /= ((2) as f64);
                temp += self.dR[((count).wrapping_add(2)) as usize];
                temp += self.dR[((count).wrapping_add(1)) as usize];
                self.slowIIRBR += (temp / ((128) as f64));
                inputSampleL = (self.fastIIRBL - (self.slowIIRBL / slowTaper));
                inputSampleR = (self.fastIIRBR - (self.slowIIRBR / slowTaper));
            }
            inputSampleL /= fastTaper;
            inputSampleR /= fastTaper;
            inputSampleL /= lowspeedscale;
            inputSampleR /= lowspeedscale;
            bridgerectifierL = fabs(inputSampleL);
            if (bridgerectifierL > 1.5707963300000001_f64) {
                bridgerectifierL = 1.5707963300000001_f64;
            }
            bridgerectifierL = sin(bridgerectifierL);
            if (inputSampleL > 0_f64) {
                inputSampleL = bridgerectifierL;
            } else {
                inputSampleL = (-bridgerectifierL);
            }
            bridgerectifierR = fabs(inputSampleR);
            if (bridgerectifierR > 1.5707963300000001_f64) {
                bridgerectifierR = 1.5707963300000001_f64;
            }
            bridgerectifierR = sin(bridgerectifierR);
            if (inputSampleR > 0_f64) {
                inputSampleR = bridgerectifierR;
            } else {
                inputSampleR = (-bridgerectifierR);
            }
            randy = (((0.55000000000000004_f64 + tempRandy)
                + ((((self.base.rand()) as f64) / ((2147483647) as f64)) * tempRandy))
                * noise);
            inputSampleL *= (1_f64 - randy);
            inputSampleL += (self.prevInputSampleL * randy);
            self.prevInputSampleL = drySampleL;
            inputSampleR *= (1_f64 - randy);
            inputSampleR += (self.prevInputSampleR * randy);
            self.prevInputSampleR = drySampleR;
            self.flip = (!self.flip);
            if (outputgain != 1_f64) {
                inputSampleL *= outputgain;
                inputSampleR *= outputgain;
            }
            if (invdrywet != 1_f64) {
                inputSampleL *= invdrywet;
                inputSampleR *= invdrywet;
            }
            if (dry != 1_f64) {
                drySampleL *= dry;
                drySampleR *= dry;
            }
            if (fabs(drySampleL) > 0_f64) {
                inputSampleL += drySampleL;
            }
            if (fabs(drySampleR) > 0_f64) {
                inputSampleR += drySampleR;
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
