// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows ADClip7: port of `libs/airwindows/src/{ADClip7.h, ADClip7.cpp, ADClip7Proc.cpp}` as shipped in Surge XT.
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

pub struct ADClip7 {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    lastSampleL: f64,
    lastSampleR: f64,
    bL: Vec<f32>,
    bR: Vec<f32>,
    gcount: i32,
    lowsL: f64,
    lowsR: f64,
    iirLowsAL: f64,
    iirLowsAR: f64,
    iirLowsBL: f64,
    iirLowsBR: f64,
    refclipL: f64,
    refclipR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl ADClip7 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(ADClip7 {
            base: AwBase::new(4),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            lastSampleL: 0.0,
            lastSampleR: 0.0,
            bL: vec![0.0; 22200],
            bR: vec![0.0; 22200],
            gcount: 0,
            lowsL: 0.0,
            lowsR: 0.0,
            iirLowsAL: 0.0,
            iirLowsAR: 0.0,
            iirLowsBL: 0.0,
            iirLowsBR: 0.0,
            refclipL: 0.0,
            refclipR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((0_f64) as f32);
        self.lastSampleL = 0_f64;
        self.lastSampleR = 0_f64;
        {
            let mut count: i32 = 0;
            while (count < 22199) {
                self.bL[(count) as usize] = ((0) as f32);
                self.bR[(count) as usize] = ((0) as f32);
                count = count.wrapping_add(1);
            }
        }
        self.gcount = 0;
        self.lowsL = ((0) as f64);
        self.lowsR = ((0) as f64);
        self.refclipL = 0.98999999999999999_f64;
        self.refclipR = 0.98999999999999999_f64;
        self.iirLowsAL = 0_f64;
        self.iirLowsAR = 0_f64;
        self.iirLowsBL = 0_f64;
        self.iirLowsBR = 0_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for ADClip7 {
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
                    vst_strncpy(text, "Boost");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Soften");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Enhance");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Mode");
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
                        ((((if isExternal { extVal } else { self.A }) as f64) * 18_f64) as f32),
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
                    'sw2: {
                        let __sw = ((((if isExternal { extVal } else { self.D }) as f64)
                            * 2.9990000000000001_f64) as i32);
                        match __sw {
                            0 => {
                                vst_strncpy(text, "Normal");
                                break 'sw2;
                            }
                            1 => {
                                vst_strncpy(text, "Gain Matched");
                                break 'sw2;
                            }
                            2 => {
                                vst_strncpy(text, "Clipped Only");
                                break 'sw2;
                            }
                            _ => {
                                break 'sw2;
                            }
                        }
                    }
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn get_integral_display_for_value(
        &mut self,
        mut index: i32,
        mut value: f32,
        text: &mut String,
    ) {
        let mut iv: i32 = ((((value) as f64) * 2.9990000000000001_f64) as i32);
        'sw1: {
            let __sw = ((((value) as f64) * 2.9990000000000001_f64) as i32);
            match __sw {
                0 => {
                    vst_strncpy(text, "Normal");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Gain Matched");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Clipped Only");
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
        txt: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f32 = ((atof(txt)) as f32);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    (*f) = ((((v) as f64) / 18_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || !__any {
                __ft = true;
                {
                    (*f) = ((((v) as f64) / 100_f64) as f32);
                    break 'sw1;
                }
            }
        }
        return true;
    }

    fn is_parameter_integral(&mut self, mut index: i32) -> bool {
        return (index == 3);
    }

    fn parameter_integral_upper_bound(&mut self, mut index: i32) -> i32 {
        return 2;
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
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "");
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
        let mut fpOld: f64 = 0.6180339887498949_f64;
        let mut fpNew: f64 = (1_f64 - fpOld);
        let mut inputGain: f64 = pow(10_f64, ((((self.A) as f64) * 18_f64) / 20_f64));
        let mut softness: f64 = (((self.B) as f64) * fpNew);
        let mut hardness: f64 = (1_f64 - softness);
        let mut highslift: f64 = (0.307_f64 * ((self.C) as f64));
        let mut adjust: f64 = (pow(highslift, ((3) as f64)) * 0.41599999999999998_f64);
        let mut subslift: f64 = (0.79600000000000004_f64 * ((self.C) as f64));
        let mut calibsubs: f64 = (subslift / ((53) as f64));
        let mut invcalibsubs: f64 = (1_f64 - calibsubs);
        let mut subs: f64 = (0.81000000000000005_f64 + (calibsubs * ((2) as f64)));
        let mut bridgerectifier: f64 = 0.0;
        let mut mode: i32 =
            ((floor((((self.D) as f64) * 2.9990000000000001_f64))) as i32).wrapping_add(1);
        let mut overshootL: f64 = 0.0;
        let mut overshootR: f64 = 0.0;
        let mut offsetH1: f64 = 1.8400000000000001_f64;
        offsetH1 *= overallscale;
        let mut offsetH2: f64 = (offsetH1 * 1.8999999999999999_f64);
        let mut offsetH3: f64 = (offsetH1 * 2.7000000000000002_f64);
        let mut offsetL1: f64 = ((612) as f64);
        offsetL1 *= overallscale;
        let mut offsetL2: f64 = (offsetL1 * 2_f64);
        let mut refH1: i32 = ((floor(offsetH1)) as i32);
        let mut refH2: i32 = ((floor(offsetH2)) as i32);
        let mut refH3: i32 = ((floor(offsetH3)) as i32);
        let mut refL1: i32 = ((floor(offsetL1)) as i32);
        let mut refL2: i32 = ((floor(offsetL2)) as i32);
        let mut temp: i32 = 0;
        let mut fractionH1: f64 = (offsetH1 - floor(offsetH1));
        let mut fractionH2: f64 = (offsetH2 - floor(offsetH2));
        let mut fractionH3: f64 = (offsetH3 - floor(offsetH3));
        let mut minusH1: f64 = (1_f64 - fractionH1);
        let mut minusH2: f64 = (1_f64 - fractionH2);
        let mut minusH3: f64 = (1_f64 - fractionH3);
        let mut highsL: f64 = 0_f64;
        let mut highsR: f64 = 0_f64;
        let mut count: i32 = 0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            if (inputGain != 1_f64) {
                inputSampleL *= inputGain;
                inputSampleR *= inputGain;
            }
            overshootL = (fabs(inputSampleL) - self.refclipL);
            overshootR = (fabs(inputSampleR) - self.refclipR);
            if (overshootL < 0_f64) {
                overshootL = 0_f64;
            }
            if (overshootR < 0_f64) {
                overshootR = 0_f64;
            }
            if ((self.gcount < 0) || (self.gcount > 11020)) {
                self.gcount = 11020;
            }
            count = self.gcount;
            self.bL[((count).wrapping_add(11020)) as usize] = {
                let __t = ((overshootL) as f32);
                self.bL[(count) as usize] = __t;
                __t
            };
            self.bR[((count).wrapping_add(11020)) as usize] = {
                let __t = ((overshootR) as f32);
                self.bR[(count) as usize] = __t;
                __t
            };
            self.gcount = self.gcount.wrapping_sub(1);
            if (highslift > 0_f64) {
                temp = (count).wrapping_add(refH3);
                highsL = (-(((self.bL[(temp) as usize]) as f64) * minusH3));
                highsL -= ((self.bL[((temp).wrapping_add(1)) as usize]) as f64);
                highsL -= (((self.bL[((temp).wrapping_add(2)) as usize]) as f64) * fractionH3);
                highsL += ((((self.bL[(temp) as usize]
                    - self.bL[((temp).wrapping_add(1)) as usize])
                    - (self.bL[((temp).wrapping_add(1)) as usize]
                        - self.bL[((temp).wrapping_add(2)) as usize]))
                    / ((50) as f32)) as f64);
                highsL *= adjust;
                highsR = (-(((self.bR[(temp) as usize]) as f64) * minusH3));
                highsR -= ((self.bR[((temp).wrapping_add(1)) as usize]) as f64);
                highsR -= (((self.bR[((temp).wrapping_add(2)) as usize]) as f64) * fractionH3);
                highsR += ((((self.bR[(temp) as usize]
                    - self.bR[((temp).wrapping_add(1)) as usize])
                    - (self.bR[((temp).wrapping_add(1)) as usize]
                        - self.bR[((temp).wrapping_add(2)) as usize]))
                    / ((50) as f32)) as f64);
                highsR *= adjust;
                temp = (count).wrapping_add(refH2);
                highsL += (((self.bL[(temp) as usize]) as f64) * minusH2);
                highsL += ((self.bL[((temp).wrapping_add(1)) as usize]) as f64);
                highsL += (((self.bL[((temp).wrapping_add(2)) as usize]) as f64) * fractionH2);
                highsL -= ((((self.bL[(temp) as usize]
                    - self.bL[((temp).wrapping_add(1)) as usize])
                    - (self.bL[((temp).wrapping_add(1)) as usize]
                        - self.bL[((temp).wrapping_add(2)) as usize]))
                    / ((50) as f32)) as f64);
                highsL *= adjust;
                highsR += (((self.bR[(temp) as usize]) as f64) * minusH2);
                highsR += ((self.bR[((temp).wrapping_add(1)) as usize]) as f64);
                highsR += (((self.bR[((temp).wrapping_add(2)) as usize]) as f64) * fractionH2);
                highsR -= ((((self.bR[(temp) as usize]
                    - self.bR[((temp).wrapping_add(1)) as usize])
                    - (self.bR[((temp).wrapping_add(1)) as usize]
                        - self.bR[((temp).wrapping_add(2)) as usize]))
                    / ((50) as f32)) as f64);
                highsR *= adjust;
                temp = (count).wrapping_add(refH1);
                highsL -= (((self.bL[(temp) as usize]) as f64) * minusH1);
                highsL -= ((self.bL[((temp).wrapping_add(1)) as usize]) as f64);
                highsL -= (((self.bL[((temp).wrapping_add(2)) as usize]) as f64) * fractionH1);
                highsL += ((((self.bL[(temp) as usize]
                    - self.bL[((temp).wrapping_add(1)) as usize])
                    - (self.bL[((temp).wrapping_add(1)) as usize]
                        - self.bL[((temp).wrapping_add(2)) as usize]))
                    / ((50) as f32)) as f64);
                highsL *= adjust;
                highsR -= (((self.bR[(temp) as usize]) as f64) * minusH1);
                highsR -= ((self.bR[((temp).wrapping_add(1)) as usize]) as f64);
                highsR -= (((self.bR[((temp).wrapping_add(2)) as usize]) as f64) * fractionH1);
                highsR += ((((self.bR[(temp) as usize]
                    - self.bR[((temp).wrapping_add(1)) as usize])
                    - (self.bR[((temp).wrapping_add(1)) as usize]
                        - self.bR[((temp).wrapping_add(2)) as usize]))
                    / ((50) as f32)) as f64);
                highsR *= adjust;
            }
            bridgerectifier = sin((fabs(highsL) * hardness));
            if (highsL > ((0) as f64)) {
                highsL = bridgerectifier;
            } else {
                highsL = (-bridgerectifier);
            }
            bridgerectifier = sin((fabs(highsR) * hardness));
            if (highsR > ((0) as f64)) {
                highsR = bridgerectifier;
            } else {
                highsR = (-bridgerectifier);
            }
            if (subslift > 0_f64) {
                self.lowsL *= subs;
                self.lowsR *= subs;
                temp = (count).wrapping_add(refL1);
                self.lowsL -= ((self.bL[((temp).wrapping_add(127)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(113)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(109)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(107)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(103)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(101)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(97)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(89)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(83)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(79)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(73)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(71)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(67)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(61)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(59)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(53)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(47)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(43)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(41)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(37)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(31)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(29)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(23)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(19)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(17)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(13)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(11)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(7)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(5)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(3)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(2)) as usize]) as f64);
                self.lowsL -= ((self.bL[((temp).wrapping_add(1)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(127)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(113)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(109)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(107)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(103)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(101)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(97)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(89)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(83)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(79)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(73)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(71)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(67)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(61)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(59)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(53)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(47)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(43)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(41)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(37)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(31)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(29)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(23)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(19)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(17)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(13)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(11)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(7)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(5)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(3)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(2)) as usize]) as f64);
                self.lowsR -= ((self.bR[((temp).wrapping_add(1)) as usize]) as f64);
                self.lowsL *= subs;
                self.lowsL *= subs;
                self.lowsR *= subs;
                self.lowsR *= subs;
                temp = (count).wrapping_add(refL2);
                self.lowsL += ((self.bL[((temp).wrapping_add(127)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(113)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(109)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(107)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(103)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(101)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(97)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(89)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(83)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(79)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(73)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(71)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(67)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(61)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(59)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(53)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(47)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(43)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(41)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(37)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(31)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(29)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(23)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(19)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(17)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(13)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(11)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(7)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(5)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(3)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(2)) as usize]) as f64);
                self.lowsL += ((self.bL[((temp).wrapping_add(1)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(127)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(113)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(109)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(107)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(103)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(101)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(97)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(89)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(83)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(79)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(73)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(71)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(67)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(61)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(59)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(53)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(47)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(43)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(41)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(37)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(31)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(29)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(23)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(19)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(17)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(13)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(11)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(7)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(5)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(3)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(2)) as usize]) as f64);
                self.lowsR += ((self.bR[((temp).wrapping_add(1)) as usize]) as f64);
                self.lowsL *= subs;
                self.lowsR *= subs;
            }
            bridgerectifier = sin((fabs(self.lowsL) * softness));
            if (self.lowsL > ((0) as f64)) {
                self.lowsL = bridgerectifier;
            } else {
                self.lowsL = (-bridgerectifier);
            }
            bridgerectifier = sin((fabs(self.lowsR) * softness));
            if (self.lowsR > ((0) as f64)) {
                self.lowsR = bridgerectifier;
            } else {
                self.lowsR = (-bridgerectifier);
            }
            self.iirLowsAL = ((self.iirLowsAL * invcalibsubs) + (self.lowsL * calibsubs));
            self.lowsL = self.iirLowsAL;
            bridgerectifier = sin(fabs(self.lowsL));
            if (self.lowsL > ((0) as f64)) {
                self.lowsL = bridgerectifier;
            } else {
                self.lowsL = (-bridgerectifier);
            }
            self.iirLowsAR = ((self.iirLowsAR * invcalibsubs) + (self.lowsR * calibsubs));
            self.lowsR = self.iirLowsAR;
            bridgerectifier = sin(fabs(self.lowsR));
            if (self.lowsR > ((0) as f64)) {
                self.lowsR = bridgerectifier;
            } else {
                self.lowsR = (-bridgerectifier);
            }
            self.iirLowsBL = ((self.iirLowsBL * invcalibsubs) + (self.lowsL * calibsubs));
            self.lowsL = self.iirLowsBL;
            bridgerectifier = (sin(fabs(self.lowsL)) * 2_f64);
            if (self.lowsL > ((0) as f64)) {
                self.lowsL = bridgerectifier;
            } else {
                self.lowsL = (-bridgerectifier);
            }
            self.iirLowsBR = ((self.iirLowsBR * invcalibsubs) + (self.lowsR * calibsubs));
            self.lowsR = self.iirLowsBR;
            bridgerectifier = (sin(fabs(self.lowsR)) * 2_f64);
            if (self.lowsR > ((0) as f64)) {
                self.lowsR = bridgerectifier;
            } else {
                self.lowsR = (-bridgerectifier);
            }
            if (highslift > 0_f64) {
                inputSampleL += (highsL * (1_f64 - fabs((inputSampleL * hardness))));
            }
            if (subslift > 0_f64) {
                inputSampleL += (self.lowsL * (1_f64 - fabs((inputSampleL * softness))));
            }
            if (highslift > 0_f64) {
                inputSampleR += (highsR * (1_f64 - fabs((inputSampleR * hardness))));
            }
            if (subslift > 0_f64) {
                inputSampleR += (self.lowsR * (1_f64 - fabs((inputSampleR * softness))));
            }
            if ((inputSampleL > self.refclipL) && (self.refclipL > 0.90000000000000002_f64)) {
                self.refclipL -= 0.01_f64;
            }
            if ((inputSampleL < (-self.refclipL)) && (self.refclipL > 0.90000000000000002_f64)) {
                self.refclipL -= 0.01_f64;
            }
            if (self.refclipL < 0.98999999999999999_f64) {
                self.refclipL += 1.0000000000000001E-5_f64;
            }
            if ((inputSampleR > self.refclipR) && (self.refclipR > 0.90000000000000002_f64)) {
                self.refclipR -= 0.01_f64;
            }
            if ((inputSampleR < (-self.refclipR)) && (self.refclipR > 0.90000000000000002_f64)) {
                self.refclipR -= 0.01_f64;
            }
            if (self.refclipR < 0.98999999999999999_f64) {
                self.refclipR += 1.0000000000000001E-5_f64;
            }
            if (self.lastSampleL >= self.refclipL) {
                if (inputSampleL < self.refclipL) {
                    self.lastSampleL = ((self.refclipL * hardness) + (inputSampleL * softness));
                } else {
                    self.lastSampleL = self.refclipL;
                }
            }
            if (self.lastSampleR >= self.refclipR) {
                if (inputSampleR < self.refclipR) {
                    self.lastSampleR = ((self.refclipR * hardness) + (inputSampleR * softness));
                } else {
                    self.lastSampleR = self.refclipR;
                }
            }
            if (self.lastSampleL <= (-self.refclipL)) {
                if (inputSampleL > (-self.refclipL)) {
                    self.lastSampleL = (((-self.refclipL) * hardness) + (inputSampleL * softness));
                } else {
                    self.lastSampleL = (-self.refclipL);
                }
            }
            if (self.lastSampleR <= (-self.refclipR)) {
                if (inputSampleR > (-self.refclipR)) {
                    self.lastSampleR = (((-self.refclipR) * hardness) + (inputSampleR * softness));
                } else {
                    self.lastSampleR = (-self.refclipR);
                }
            }
            if (inputSampleL > self.refclipL) {
                if (self.lastSampleL < self.refclipL) {
                    inputSampleL = ((self.refclipL * hardness) + (self.lastSampleL * softness));
                } else {
                    inputSampleL = self.refclipL;
                }
            }
            if (inputSampleR > self.refclipR) {
                if (self.lastSampleR < self.refclipR) {
                    inputSampleR = ((self.refclipR * hardness) + (self.lastSampleR * softness));
                } else {
                    inputSampleR = self.refclipR;
                }
            }
            if (inputSampleL < (-self.refclipL)) {
                if (self.lastSampleL > (-self.refclipL)) {
                    inputSampleL = (((-self.refclipL) * hardness) + (self.lastSampleL * softness));
                } else {
                    inputSampleL = (-self.refclipL);
                }
            }
            if (inputSampleR < (-self.refclipR)) {
                if (self.lastSampleR > (-self.refclipR)) {
                    inputSampleR = (((-self.refclipR) * hardness) + (self.lastSampleR * softness));
                } else {
                    inputSampleR = (-self.refclipR);
                }
            }
            self.lastSampleL = inputSampleL;
            self.lastSampleR = inputSampleR;
            'sw1: {
                let __sw = mode;
                match __sw {
                    1 => {
                        break 'sw1;
                    }
                    2 => {
                        inputSampleL /= inputGain;
                        inputSampleR /= inputGain;
                        break 'sw1;
                    }
                    3 => {
                        inputSampleL = ((overshootL + highsL) + self.lowsL);
                        inputSampleR = ((overshootR + highsR) + self.lowsR);
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            if (inputSampleL > self.refclipL) {
                inputSampleL = self.refclipL;
            }
            if (inputSampleL < (-self.refclipL)) {
                inputSampleL = (-self.refclipL);
            }
            if (inputSampleR > self.refclipR) {
                inputSampleR = self.refclipR;
            }
            if (inputSampleR < (-self.refclipR)) {
                inputSampleR = (-self.refclipR);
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
