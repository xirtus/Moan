// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows BussColors4: port of `libs/airwindows/src/{BussColors4.h, BussColors4.cpp, BussColors4Proc.cpp}` as shipped in Surge XT.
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

pub struct BussColors4 {
    pub base: AwBase,
    bL: [f64; 175],
    bR: [f64; 175],
    dL: [f64; 100],
    dR: [f64; 100],
    c: [i32; 35],
    g: [f64; 9],
    outg: [f64; 9],
    controlL: f64,
    controlR: f64,
    slowdynL: f64,
    slowdynR: f64,
    gcount: i32,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl BussColors4 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(BussColors4 {
            base: AwBase::new(4),
            bL: [0.0; 175],
            bR: [0.0; 175],
            dL: [0.0; 100],
            dR: [0.0; 100],
            c: [0; 35],
            g: [0.0; 9],
            outg: [0.0; 9],
            controlL: 0.0,
            controlR: 0.0,
            slowdynL: 0.0,
            slowdynR: 0.0,
            gcount: 0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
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
        self.D = ((1_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 174) {
                self.bL[(count) as usize] = ((0) as f64);
                self.bR[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 99) {
                self.dL[(count) as usize] = ((0) as f64);
                self.dR[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 34) {
                self.c[(count) as usize] = count;
                count = count.wrapping_add(1);
            }
        }
        self.g[1] = pow(10_f64, ((-5.2000000000000002_f64) / 14_f64));
        self.g[2] = pow(10_f64, ((-6.2000000000000002_f64) / 14_f64));
        self.g[3] = pow(10_f64, ((-2.8999999999999999_f64) / 14_f64));
        self.g[4] = pow(10_f64, ((-1.1000000000000001_f64) / 14_f64));
        self.g[5] = pow(10_f64, ((-5.0999999999999996_f64) / 14_f64));
        self.g[6] = pow(10_f64, ((-3.6000000000000001_f64) / 14_f64));
        self.g[7] = pow(10_f64, ((-2.2999999999999998_f64) / 14_f64));
        self.g[8] = pow(10_f64, ((-2.8999999999999999_f64) / 14_f64));
        self.outg[1] = pow(10_f64, ((-0.29999999999999999_f64) / 14_f64));
        self.outg[2] = pow(10_f64, (0.5_f64 / 14_f64));
        self.outg[3] = pow(10_f64, ((-0.69999999999999996_f64) / 14_f64));
        self.outg[4] = pow(10_f64, ((-0.59999999999999998_f64) / 14_f64));
        self.outg[5] = pow(10_f64, ((-0.20000000000000001_f64) / 14_f64));
        self.outg[6] = pow(10_f64, (0.29999999999999999_f64 / 14_f64));
        self.outg[7] = pow(10_f64, (0.10000000000000001_f64 / 14_f64));
        self.outg[8] = pow(10_f64, (0.90000000000000002_f64 / 14_f64));
        self.controlL = ((0) as f64);
        self.controlR = ((0) as f64);
        self.slowdynL = ((0) as f64);
        self.slowdynR = ((0) as f64);
        self.gcount = 0;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for BussColors4 {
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
                    vst_strncpy(text, "Color");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Input Gain");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Makeup Gain");
                    break 'sw1;
                }
                3 => {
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
                    'sw2: {
                        let __sw = ((((if isExternal { extVal } else { self.A }) as f64)
                            * 7.9989999999999996_f64) as i32);
                        match __sw {
                            0 => {
                                vst_strncpy(text, "Dark");
                                break 'sw2;
                            }
                            1 => {
                                vst_strncpy(text, "Rock");
                                break 'sw2;
                            }
                            2 => {
                                vst_strncpy(text, "Lush");
                                break 'sw2;
                            }
                            3 => {
                                vst_strncpy(text, "Vibe");
                                break 'sw2;
                            }
                            4 => {
                                vst_strncpy(text, "Holo");
                                break 'sw2;
                            }
                            5 => {
                                vst_strncpy(text, "Punch");
                                break 'sw2;
                            }
                            6 => {
                                vst_strncpy(text, "Steel");
                                break 'sw2;
                            }
                            7 => {
                                vst_strncpy(text, "Tube");
                                break 'sw2;
                            }
                            _ => {
                                break 'sw2;
                            }
                        }
                    }
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        (((((if isExternal { extVal } else { self.B }) as f64) * 36_f64) - 18_f64)
                            as f32),
                        text,
                    );
                    break 'sw1;
                }
                2 => {
                    self.base.float2string(
                        (((((if isExternal { extVal } else { self.C }) as f64) * 36_f64) - 18_f64)
                            as f32),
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn is_parameter_integral(&mut self, mut index: i32) -> bool {
        if (index == 0) {
            return true;
        }
        return false;
    }

    fn parameter_integral_upper_bound(&mut self, mut index: i32) -> i32 {
        if (index == 0) {
            return 7;
        }
        return (-1);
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
            let __any = matches!(__sw, 1 | 2);
            if __ft || matches!(__sw, 1 | 2) {
                __ft = true;
                {
                    (*f) = (((((v) as f64) + 18_f64) / 36_f64) as f32);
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

    fn get_integral_display_for_value(
        &mut self,
        mut index: i32,
        mut value: f32,
        text: &mut String,
    ) {
        'sw1: {
            let __sw = ((((value) as f64) * 7.9989999999999996_f64) as i32);
            match __sw {
                0 => {
                    vst_strncpy(text, "Dark");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Rock");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Lush");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Vibe");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Holo");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "Punch");
                    break 'sw1;
                }
                6 => {
                    vst_strncpy(text, "Steel");
                    break 'sw1;
                }
                7 => {
                    vst_strncpy(text, "Tube");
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
        if (overallscale < 1_f64) {
            overallscale = 1_f64;
        }
        if (overallscale > 4.5_f64) {
            overallscale = 4.5_f64;
        }
        let mut maxConvolutionBufferSize: i32 = ((34_f64 * overallscale) as i32);
        {
            let mut count: i32 = 0;
            while (count < 34) {
                self.c[(count) as usize] = ((((count) as f64) * overallscale) as i32);
                count = count.wrapping_add(1);
            }
        }
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut applyconvL: f64 = 0.0;
        let mut applyconvR: f64 = 0.0;
        let mut offsetA: i32 = 3;
        let mut dynamicconvL: f64 = 3_f64;
        let mut dynamicconvR: f64 = 3_f64;
        let mut gain: f64 = 0.436_f64;
        let mut outgain: f64 = 1_f64;
        let mut bridgerectifier: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut console: i32 =
            ((((self.A) as f64) * 7.9989999999999996_f64) as i32).wrapping_add(1);
        'sw1: {
            let __sw = console;
            match __sw {
                1 => {
                    offsetA = 4;
                    gain = self.g[1];
                    outgain = self.outg[1];
                    break 'sw1;
                }
                2 => {
                    offsetA = 3;
                    gain = self.g[2];
                    outgain = self.outg[2];
                    break 'sw1;
                }
                3 => {
                    offsetA = 5;
                    gain = self.g[3];
                    outgain = self.outg[3];
                    break 'sw1;
                }
                4 => {
                    offsetA = 8;
                    gain = self.g[4];
                    outgain = self.outg[4];
                    break 'sw1;
                }
                5 => {
                    offsetA = 5;
                    gain = self.g[5];
                    outgain = self.outg[5];
                    break 'sw1;
                }
                6 => {
                    offsetA = 7;
                    gain = self.g[6];
                    outgain = self.outg[6];
                    break 'sw1;
                }
                7 => {
                    offsetA = 7;
                    gain = self.g[7];
                    outgain = self.outg[7];
                    break 'sw1;
                }
                8 => {
                    offsetA = 6;
                    gain = self.g[8];
                    outgain = self.outg[8];
                    break 'sw1;
                }
                _ => {}
            }
        }
        offsetA = ((((offsetA) as f64) * overallscale) as i32);
        if (offsetA < 3) {
            offsetA = 3;
        }
        gain *= pow(10_f64, (((((self.B) as f64) * 36_f64) - 18_f64) / 14_f64));
        outgain *= pow(
            10_f64,
            ((((((self.C) as f64) * 36_f64) - 18_f64) + 3.2999999999999998_f64) / 14_f64),
        );
        let mut wet: f64 = ((self.D) as f64);
        let mut dry: f64 = (1_f64 - wet);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            if (gain != 1_f64) {
                inputSampleL *= gain;
                inputSampleR *= gain;
            }
            bridgerectifier = fabs(inputSampleL);
            self.slowdynL *= 0.99899999999999999_f64;
            self.slowdynL += bridgerectifier;
            if (self.slowdynL > 1.5_f64) {
                self.slowdynL = 1.5_f64;
            }
            dynamicconvL = (2.5_f64 + self.slowdynL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1_f64;
            } else {
                bridgerectifier = sin(bridgerectifier);
            }
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = bridgerectifier;
            } else {
                inputSampleL = (-bridgerectifier);
            }
            bridgerectifier = fabs(inputSampleR);
            self.slowdynR *= 0.99899999999999999_f64;
            self.slowdynR += bridgerectifier;
            if (self.slowdynR > 1.5_f64) {
                self.slowdynR = 1.5_f64;
            }
            dynamicconvR = (2.5_f64 + self.slowdynR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1_f64;
            } else {
                bridgerectifier = sin(bridgerectifier);
            }
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = bridgerectifier;
            } else {
                inputSampleR = (-bridgerectifier);
            }
            if ((self.gcount < 0) || (self.gcount > 44)) {
                self.gcount = 44;
            }
            self.dL[((self.gcount).wrapping_add(44)) as usize] = {
                let __t = fabs(inputSampleL);
                self.dL[(self.gcount) as usize] = __t;
                __t
            };
            self.controlL += (self.dL[(self.gcount) as usize] / ((offsetA) as f64));
            self.controlL -=
                (self.dL[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
            self.controlL -= 9.9999999999999995E-7_f64;
            if (self.controlL < ((0) as f64)) {
                self.controlL = ((0) as f64);
            }
            if (self.controlL > ((100) as f64)) {
                self.controlL = ((100) as f64);
            }
            applyconvL = ((self.controlL / ((offsetA) as f64)) * dynamicconvL);
            self.dR[((self.gcount).wrapping_add(44)) as usize] = {
                let __t = fabs(inputSampleR);
                self.dR[(self.gcount) as usize] = __t;
                __t
            };
            self.controlR += (self.dR[(self.gcount) as usize] / ((offsetA) as f64));
            self.controlR -=
                (self.dR[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
            self.controlR -= 9.9999999999999995E-7_f64;
            if (self.controlR < ((0) as f64)) {
                self.controlR = ((0) as f64);
            }
            if (self.controlR > ((100) as f64)) {
                self.controlR = ((100) as f64);
            }
            applyconvR = ((self.controlR / ((offsetA) as f64)) * dynamicconvR);
            self.gcount = self.gcount.wrapping_sub(1);
            {
                let mut count: i32 = maxConvolutionBufferSize;
                while (count > 0) {
                    self.bL[(count) as usize] = self.bL[((count).wrapping_sub(1)) as usize];
                    count = count.wrapping_sub(1);
                }
            }
            self.bL[0] = inputSampleL;
            {
                let mut count: i32 = maxConvolutionBufferSize;
                while (count > 0) {
                    self.bR[(count) as usize] = self.bR[((count).wrapping_sub(1)) as usize];
                    count = count.wrapping_sub(1);
                }
            }
            self.bR[0] = inputSampleR;
            'sw2: {
                let __sw = console;
                match __sw {
                    1 => {
                        inputSampleL += (self.bL[(self.c[1]) as usize]
                            * (0.61283288942201319_f64 + (2.4011410669522E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[2]) as usize]
                            * (0.24036380659761222_f64 - (2.0789518206241E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[3]) as usize]
                            * (0.091046697617179165_f64
                                + (1.2829642741548001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[4]) as usize]
                            * (0.023782907685540249_f64 - (1.767364647044E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[5]) as usize]
                            * (0.028328184902759651_f64 - (1.3536187747384E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[6]) as usize]
                            * (0.032687976792159373_f64 + (1.5035126653359E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[7]) as usize]
                            * (0.040244642026555859_f64 - (1.5034923056735E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[8]) as usize]
                            * (0.018648900743186959_f64
                                + (1.4513281680641999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[9]) as usize]
                            * (0.016327319541003221_f64 - (1.5509089075614E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[10]) as usize]
                            * (0.0031890709055558898_f64
                                - (1.4784812076549999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[11]) as usize]
                            * (0.0020857346522186902_f64
                                - (1.5350520779464999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[12]) as usize]
                            * (0.0090703390151961397_f64 - (1.544296415725E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[13]) as usize]
                            * (0.0019945879414801299_f64 - (1.5595640046297E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[14]) as usize]
                            * (0.00705979153201755_f64 - (1.5730069418051001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[15]) as usize]
                            * (0.0042948897541272204_f64
                                - (1.5743697943504999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[16]) as usize]
                            * (0.0049772487870493598_f64
                                - (1.6014760011860999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[17]) as usize]
                            * (0.0050605930556235296_f64
                                - (1.6194824072465999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[18]) as usize]
                            * (0.0048343222328562103_f64
                                - (1.6329050124225001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[19]) as usize]
                            * (0.0049510042088600501_f64
                                - (1.6297509798748999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[20]) as usize]
                            * (0.0048931952055511502_f64
                                - (1.6472839684660999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[21]) as usize]
                            * (0.0048917765797030803_f64 - (1.679187586663E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[22]) as usize]
                            * (0.0048790089470704401_f64
                                - (1.6755993898533999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[23]) as usize]
                            * (0.0048623400933556103_f64 - (1.6968157345446E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[24]) as usize]
                            * (0.0048573749028873597_f64
                                - (1.7180713324431001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[25]) as usize]
                            * (0.0048410607056345503_f64
                                - (1.7251073661092001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[26]) as usize]
                            * (0.0048321942940840997_f64 - (1.7321683790891E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[27]) as usize]
                            * (0.0048201359743755001_f64
                                - (1.7392186866487999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[28]) as usize]
                            * (0.0048094962805149697_f64
                                - (1.7569098775602001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[29]) as usize]
                            * (0.0047999205560404897_f64 - (1.7746046369449E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[30]) as usize]
                            * (0.0047875075798698699_f64 - (1.7745630047554E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[31]) as usize]
                            * (0.0047782865118573999_f64
                                - (1.7958043287604001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[32]) as usize]
                            * (0.0047690654438449403_f64
                                - (1.8170456527652999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[33]) as usize]
                            * (0.0047570071241363398_f64 - (1.8099144598088E-4_f64 * applyconvL)));
                        break 'sw2;
                    }
                    2 => {
                        inputSampleL += (self.bL[(self.c[1]) as usize]
                            * (0.67887916185274055_f64 + (6.8787552301086E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[2]) as usize]
                            * (0.25671050678827934_f64 + (1.769174945449E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[3]) as usize]
                            * (0.1513583989661528_f64 + (7.4814803650429996E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[4]) as usize]
                            * (0.11813512969090802_f64 + (5.1911381213589997E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[5]) as usize]
                            * (0.083291043471664286_f64
                                + (1.8710546597940001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[6]) as usize]
                            * (0.076638174561039357_f64
                                + (2.7513590717050002E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[7]) as usize]
                            * (0.054775861521487591_f64
                                + (7.4484321267900001E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[8]) as usize]
                            * (0.055473147371877862_f64 + (1.025289931145E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[9]) as usize]
                            * (0.038229483565407112_f64
                                - (2.4979156145700002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[10]) as usize]
                            * (0.041993833408417128_f64
                                - (6.7328840674000002E-7_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[11]) as usize]
                            * (0.026957965423396939_f64
                                - (7.9670460654799998E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[12]) as usize]
                            * (0.032287150594318782_f64
                                - (5.7971181672200002E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[13]) as usize]
                            * (0.018469296898191871_f64
                                - (9.8401780494999998E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[14]) as usize]
                            * (0.025280504350459511_f64
                                - (7.0118979248400003E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[15]) as usize]
                            * (0.012078448468597651_f64 - (1.522630289356E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[16]) as usize]
                            * (0.018944643783785148_f64 - (1.20545637208E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[17]) as usize]
                            * (0.0066780440759332399_f64
                                - (1.3436042838170001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[18]) as usize]
                            * (0.014084180454731299_f64
                                - (1.2464435815040001E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[19]) as usize]
                            * (0.0022869650948156902_f64
                                - (1.5067640469270001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[20]) as usize]
                            * (0.010062778913484539_f64
                                - (9.7072307911200004E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[21]) as usize]
                            * (0.0013236837354637699_f64 + (1.188847238761E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[22]) as usize]
                            * (0.0067661571557837297_f64
                                - (1.2091298448609999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[23]) as usize]
                            * (0.0042628843841855599_f64 + (1.286836943559E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[24]) as usize]
                            * (0.0040889769863968802_f64 - (1.102542567911E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[25]) as usize]
                            * (0.0066204061938275102_f64 + (1.206328529063E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[26]) as usize]
                            * (0.0019610129418359901_f64
                                - (9.5070361498100002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[27]) as usize]
                            * (0.0084562058101034197_f64 + (1.279970295678E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[28]) as usize]
                            * (3.2595215043616002E-4_f64
                                - (9.2051824137100008E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[29]) as usize]
                            * (0.0098295773743545793_f64 + (1.177745362317E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[30]) as usize]
                            * (8.6920573760513003E-4_f64
                                + (9.1375838240399996E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[31]) as usize]
                            * (0.01079020871452061_f64 + (9.0075015369700003E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[32]) as usize]
                            * (0.0016761360633445999_f64
                                + (7.3276915103800002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[33]) as usize]
                            * (0.011380500110443319_f64
                                + (9.4690820744199993E-6_f64 * applyconvL)));
                        break 'sw2;
                    }
                    3 => {
                        inputSampleL += (self.bL[(self.c[1]) as usize]
                            * (0.20641602693167951_f64 - (7.8952185394897995E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[2]) as usize]
                            * (0.076018167024598265_f64 + (2.2786334179951E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[3]) as usize]
                            * (0.039297655600192848_f64
                                - (5.4517993246352005E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[4]) as usize]
                            * (0.0029833315771110301_f64
                                - (3.3083756545638002E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[5]) as usize]
                            * (0.0072400628230461003_f64
                                + (4.5483683460811999E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[6]) as usize]
                            * (0.030731089635060362_f64
                                - (3.8190060537422998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[7]) as usize]
                            * (0.023324346925330509_f64 + (4.0347288688932E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[8]) as usize]
                            * (0.037926068690612137_f64
                                - (3.9673687335891998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[9]) as usize]
                            * (0.02437059376675688_f64 + (3.7221210539535002E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[10]) as usize]
                            * (0.034167643119795213_f64
                                - (4.0314850796952997E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[11]) as usize]
                            * (0.017616698681021271_f64 + (3.5989484330131E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[12]) as usize]
                            * (0.025382377535230521_f64
                                - (4.0149119125394001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[13]) as usize]
                            * (0.0077073734072837701_f64
                                + (3.5462118723554999E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[14]) as usize]
                            * (0.015807062284828029_f64
                                - (3.7563141307594001E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[15]) as usize]
                            * (5.5119240005586001E-4_f64
                                - (3.5409299268971003E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[16]) as usize]
                            * (0.0081855214343876797_f64
                                - (3.6507661042180001E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[17]) as usize]
                            * (0.0066184270354830398_f64
                                - (3.4550528559056001E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[18]) as usize]
                            * (0.00362447476272098_f64 - (3.5553012761239998E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[19]) as usize]
                            * (0.0095709802722574507_f64
                                - (3.4091691045337998E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[20]) as usize]
                            * (0.0019362177401665999_f64
                                - (3.4554529131667998E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[21]) as usize]
                            * (0.01005433027357935_f64 - (3.3878223153845002E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[22]) as usize]
                            * (0.0022171242880200401_f64 - (3.3481410137711E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[23]) as usize]
                            * (0.0091125563920799492_f64 - (3.3263425232666E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[24]) as usize]
                            * (0.0033966716903490899_f64
                                - (3.2634428038429998E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[25]) as usize]
                            * (0.0077409694824992397_f64
                                - (3.2599868802996002E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[26]) as usize]
                            * (0.0046390762677379401_f64 - (3.2131993173361E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[27]) as usize]
                            * (0.0065822299726037798_f64
                                - (3.2014977430210999E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[28]) as usize]
                            * (0.00550347079924993_f64 - (3.1557153256653E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[29]) as usize]
                            * (0.0058875498137532503_f64 - (3.2041307242303E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[30]) as usize]
                            * (0.0059029389841989202_f64
                                - (3.0457857428713999E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[31]) as usize]
                            * (0.005589520104418_f64 - (3.0448053548086E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[32]) as usize]
                            * (0.0059818355763429504_f64 - (3.0715064323181E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[33]) as usize]
                            * (0.0055522392971411498_f64
                                - (3.0319367948553001E-4_f64 * applyconvL)));
                        break 'sw2;
                    }
                    4 => {
                        inputSampleL -= (self.bL[(self.c[1]) as usize]
                            * (0.25867935358656502_f64 - (4.5755657070112001E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[2]) as usize]
                            * (0.11509367290253694_f64 - (1.7494270657227999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[3]) as usize]
                            * (0.067098535758917846_f64
                                - (5.8913102597723003E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[4]) as usize]
                            * (0.018710063568516809_f64
                                - (3.3873580046449998E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[5]) as usize]
                            * (0.0079479795736046507_f64
                                - (4.4224784691202998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[6]) as usize]
                            * (0.0195692181739422_f64 - (6.7189367500760004E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[7]) as usize]
                            * (0.016821202571952049_f64
                                + (3.2857446292229998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[8]) as usize]
                            * (0.034010690398242047_f64 - (1.3634182872897E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[9]) as usize]
                            * (0.023699502682326339_f64 + (2.3112685751657E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[10]) as usize]
                            * (0.034770711781171318_f64
                                - (1.8029792231599999E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[11]) as usize]
                            * (0.02024369717958201_f64 + (1.7337813374202E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[12]) as usize]
                            * (0.02819087729102172_f64 - (2.1438538665419999E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[13]) as usize]
                            * (0.01147946743141303_f64 + (1.4424066034648999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[14]) as usize]
                            * (0.018947770114688671_f64 - (2.1549146262408E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[15]) as usize]
                            * (0.0030137033034687301_f64 + (1.3527460148394E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[16]) as usize]
                            * (0.01067147835815486_f64 - (2.0960689910867999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[17]) as usize]
                            * (0.0040271539750638399_f64 - (1.442158271247E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[18]) as usize]
                            * (0.0050222170339200498_f64
                                - (1.9805767015024001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[19]) as usize]
                            * (0.0080878853330849705_f64 - (1.6095444141931E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[20]) as usize]
                            * (0.0023269658884268302_f64
                                - (1.8384470981829001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[21]) as usize]
                            * (0.0094395082132453095_f64
                                - (1.7098987347593001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[22]) as usize]
                            * (0.0019370951720083401_f64
                                - (1.8151995939590999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[23]) as usize]
                            * (0.0089971395261265896_f64
                                - (1.7385835059947999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[24]) as usize]
                            * (0.0028058433165908899_f64
                                - (1.7742164162469999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[25]) as usize]
                            * (0.0078038100195497_f64 - (1.8002500755707999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[26]) as usize]
                            * (0.0040037031049033299_f64
                                - (1.7471691087957001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[27]) as usize]
                            * (0.0066152772818692798_f64
                                - (1.8137323370346999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[28]) as usize]
                            * (0.0049654552686451796_f64 - (1.7681872601767E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[29]) as usize]
                            * (0.00580728820997532_f64 - (1.818622038979E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[30]) as usize]
                            * (0.0054930998472566602_f64
                                - (1.7722985399074999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[31]) as usize]
                            * (0.0054219477752923901_f64
                                - (1.8486900185337999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[32]) as usize]
                            * (0.0056599208099893904_f64 - (1.8005824393118E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[33]) as usize]
                            * (0.0053212156284665598_f64
                                - (1.8643189636216001E-4_f64 * applyconvL)));
                        break 'sw2;
                    }
                    5 => {
                        inputSampleL += (self.bL[(self.c[1]) as usize]
                            * (0.5918844027455189_f64 - (8.3614696684049998E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[2]) as usize]
                            * (0.24439750948076133_f64 + (2.6516783968479999E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[3]) as usize]
                            * (0.14109876103205621_f64 - (8.4048718137200008E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[4]) as usize]
                            * (0.10053507128157971_f64 + (1.7681009645980001E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[5]) as usize]
                            * (0.058592878806262377_f64
                                - (3.6139806598899998E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[6]) as usize]
                            * (0.043374068898236598_f64
                                + (7.3594118211700002E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[7]) as usize]
                            * (0.015899006805310971_f64
                                + (2.0734738798700002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[8]) as usize]
                            * (0.01087234854973281_f64 + (7.3212341202899999E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[9]) as usize]
                            * (0.0084578242967917605_f64 - (1.33058605071E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[10]) as usize]
                            * (0.00662278586618295_f64 - (4.2459473061099997E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[11]) as usize]
                            * (0.020005921937601551_f64
                                + (6.3289687906800001E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[12]) as usize]
                            * (0.013211577771675651_f64 - (1.42117159257E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[13]) as usize]
                            * (0.022499553629882381_f64
                                + (1.6393712731699999E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[14]) as usize]
                            * (0.011964920775815039_f64
                                - (5.3538522067599996E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[15]) as usize]
                            * (0.019059174270000971_f64
                                + (1.2167288203000001E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[16]) as usize]
                            * (0.0076190948210807302_f64
                                - (3.2624289511500002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[17]) as usize]
                            * (0.013627447802562391_f64
                                + (3.5927421600300002E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[18]) as usize]
                            * (0.00200183122683721_f64 - (8.9207452791000003E-7_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[19]) as usize]
                            * (0.0083304263723931495_f64
                                + (9.4676767729400008E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[20]) as usize]
                            * (0.0025848117520722402_f64
                                - (8.7429351464000001E-7_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[21]) as usize]
                            * (0.0045974447971224401_f64
                                - (4.9519758701000004E-7_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[22]) as usize]
                            * (0.0053427703099382003_f64
                                + (3.9754784715500003E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[23]) as usize]
                            * (0.0027233291960567499_f64
                                + (4.0077229097000001E-7_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[24]) as usize]
                            * (0.00637243782359372_f64 - (1.3941907217599999E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[25]) as usize]
                            * (0.0023300159032750398_f64
                                + (4.2012991574700001E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[26]) as usize]
                            * (0.0062329672779304103_f64
                                + (1.9010664855999999E-7_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[27]) as usize]
                            * (0.0027617709637680499_f64
                                + (5.8030190138499997E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[28]) as usize]
                            * (0.0055918475486626401_f64
                                + (8.0597287792000004E-7_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[29]) as usize]
                            * (0.0034318014439591901_f64
                                - (2.4370114208500002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[30]) as usize]
                            * (0.0049332542886170103_f64
                                + (3.0098574090000002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[31]) as usize]
                            * (0.0039614082768082296_f64
                                - (5.1459681788999997E-7_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[32]) as usize]
                            * (0.0044849787990249301_f64
                                + (7.4441284174300002E-6_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[33]) as usize]
                            * (0.0042514688877207602_f64
                                - (8.2346016541999997E-7_f64 * applyconvL)));
                        break 'sw2;
                    }
                    6 => {
                        inputSampleL += (self.bL[(self.c[1]) as usize]
                            * (0.09299870608542582_f64 - (9.5823623688729996E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[2]) as usize]
                            * (0.11947847710741009_f64 - (4.5008916027700003E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[3]) as usize]
                            * (0.090716062647617945_f64 + (5.639498984741E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[4]) as usize]
                            * (0.085619827708369803_f64 - (4.964855606916E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[5]) as usize]
                            * (0.06440549220820363_f64 + (2.428052139507E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[6]) as usize]
                            * (0.059879918128407462_f64
                                + (1.0186708228999999E-6_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[7]) as usize]
                            * (0.039802331358393818_f64
                                + (3.3124300490409997E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[8]) as usize]
                            * (0.036484026308969249_f64
                                - (2.1161863811419999E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[9]) as usize]
                            * (0.018268608695252479_f64
                                + (3.1151100253960001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[10]) as usize]
                            * (0.01723968622495364_f64 - (2.4506341217180002E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[11]) as usize]
                            * (0.0018758881231672399_f64
                                + (2.8382061989680001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[12]) as usize]
                            * (0.0038179642395723698_f64
                                - (3.1558154994620002E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[13]) as usize]
                            * (0.00852092214496733_f64 - (1.702651162392E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[14]) as usize]
                            * (0.00315560292270588_f64 + (2.5478616760469999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[15]) as usize]
                            * (0.01258630914496868_f64 - (4.555319243213E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[16]) as usize]
                            * (0.0053643564896357502_f64
                                + (1.8123936571009998E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[17]) as usize]
                            * (0.01272975658159178_f64 - (4.1037753061210003E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[18]) as usize]
                            * (0.0040381897517275502_f64
                                + (3.7646154928710003E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[19]) as usize]
                            * (0.010426173668974831_f64
                                - (3.6052104260409998E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[20]) as usize]
                            * (0.0012659958339005699_f64
                                + (4.3054586688520002E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[21]) as usize]
                            * (0.0074787620768833902_f64
                                - (3.7312070189770003E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[22]) as usize]
                            * (0.0014987368917532399_f64 - (5.086601800791E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[23]) as usize]
                            * (0.0050322130948803299_f64
                                - (3.6360867827830001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[24]) as usize]
                            * (0.0034299822465582099_f64
                                - (4.1030911805060002E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[25]) as usize]
                            * (0.0035558597790311701_f64
                                - (3.6989821453999997E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[26]) as usize]
                            * (0.0043720179293481702_f64
                                - (2.7202356669390001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[27]) as usize]
                            * (0.0029921787445155602_f64
                                - (4.4469547279559999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[28]) as usize]
                            * (0.0045792465248724896_f64
                                - (3.8590657788599999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[29]) as usize]
                            * (0.0029818293489202699_f64 - (2.064710931733E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[30]) as usize]
                            * (0.0043883844154058403_f64
                                - (5.2230084248660003E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[31]) as usize]
                            * (0.00323984218794705_f64 - (3.3979875358869999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[32]) as usize]
                            * (0.00407693981307314_f64 - (3.9357724368940003E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[33]) as usize]
                            * (0.00350435348467321_f64 - (5.5254639353380002E-5_f64 * applyconvL)));
                        break 'sw2;
                    }
                    7 => {
                        inputSampleL -= (self.bL[(self.c[1]) as usize]
                            * (0.23505923670562212_f64 - (2.8312859289244998E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[2]) as usize]
                            * (0.081884367045776368_f64
                                - (8.8177213513410002E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[3]) as usize]
                            * (0.05075798481700617_f64 - (1.8817166632483E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[4]) as usize]
                            * (0.00455811821873093_f64 + (1.9229029952959999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[5]) as usize]
                            * (2.7610521433660002E-4_f64 - (1.3252525469291E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[6]) as usize]
                            * (0.035292462803466262_f64 - (2.772989223299E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[7]) as usize]
                            * (0.017841115855861359_f64 + (1.0230276997291E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[8]) as usize]
                            * (0.043949507002982981_f64
                                - (5.9106071269440002E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[9]) as usize]
                            * (0.019907707805476061_f64 + (7.640328340556E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[10]) as usize]
                            * (0.040736295697417817_f64
                                - (7.7123271170899998E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[11]) as usize]
                            * (0.01349648572795252_f64 + (5.9591305759170003E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[12]) as usize]
                            * (0.031915902480037173_f64
                                - (8.4180005751509996E-5_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[13]) as usize]
                            * (0.0034879552792476602_f64
                                + (5.4891563182379997E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[14]) as usize]
                            * (0.021984962814817668_f64
                                - (8.4716011875809994E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[15]) as usize]
                            * (0.0050477115250508898_f64
                                - (5.5250605879169997E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[16]) as usize]
                            * (0.01391075698598491_f64 - (7.9296307326069996E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[17]) as usize]
                            * (0.011427625040817169_f64
                                - (5.9670367377419999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[18]) as usize]
                            * (0.0089354181502125495_f64
                                - (7.5356977581410002E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[19]) as usize]
                            * (0.01459704973464936_f64 - (5.9691996028409999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[20]) as usize]
                            * (0.0069475513522628202_f64
                                - (6.9301270978650007E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[21]) as usize]
                            * (0.01516695630808575_f64 - (6.3658000698260005E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[22]) as usize]
                            * (0.0070591731811365096_f64
                                - (6.4972090965390006E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[23]) as usize]
                            * (0.014205012091775909_f64
                                - (6.5556545761129994E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[24]) as usize]
                            * (0.0081590565680870093_f64
                                - (6.1056225347610004E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[25]) as usize]
                            * (0.01274326525552961_f64 - (6.5426528570169994E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[26]) as usize]
                            * (0.0093714692784548792_f64
                                - (6.0512678687220003E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[27]) as usize]
                            * (0.01146573981165209_f64 - (6.3815116077489998E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[28]) as usize]
                            * (0.010212943594090069_f64
                                - (5.9303978563980001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[29]) as usize]
                            * (0.01065217095323532_f64 - (6.3715054383190004E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[30]) as usize]
                            * (0.010587511966997511_f64
                                - (6.0428574802329999E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[31]) as usize]
                            * (0.01026557827762401_f64 - (6.0077761638710001E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[32]) as usize]
                            * (0.01060929183604604_f64 - (6.1147030127259996E-5_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[33]) as usize]
                            * (0.01014533525058528_f64 - (5.963567932887E-5_f64 * applyconvL)));
                        break 'sw2;
                    }
                    8 => {
                        inputSampleL -= (self.bL[(self.c[1]) as usize]
                            * (0.20641602693167951_f64 - (7.8952185394897995E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[2]) as usize]
                            * (0.076018167024598265_f64 + (2.2786334179951E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[3]) as usize]
                            * (0.039297655600192848_f64
                                - (5.4517993246352005E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[4]) as usize]
                            * (0.0029833315771110301_f64
                                - (3.3083756545638002E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[5]) as usize]
                            * (0.0072400628230461003_f64
                                + (4.5483683460811999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[6]) as usize]
                            * (0.030731089635060362_f64
                                - (3.8190060537422998E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[7]) as usize]
                            * (0.023324346925330509_f64 + (4.0347288688932E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[8]) as usize]
                            * (0.037926068690612137_f64
                                - (3.9673687335891998E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[9]) as usize]
                            * (0.02437059376675688_f64 + (3.7221210539535002E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[10]) as usize]
                            * (0.034167643119795213_f64
                                - (4.0314850796952997E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[11]) as usize]
                            * (0.017616698681021271_f64 + (3.5989484330131E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[12]) as usize]
                            * (0.025382377535230521_f64
                                - (4.0149119125394001E-4_f64 * applyconvL)));
                        inputSampleL += (self.bL[(self.c[13]) as usize]
                            * (0.0077073734072837701_f64
                                + (3.5462118723554999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[14]) as usize]
                            * (0.015807062284828029_f64
                                - (3.7563141307594001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[15]) as usize]
                            * (5.5119240005586001E-4_f64
                                - (3.5409299268971003E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[16]) as usize]
                            * (0.0081855214343876797_f64
                                - (3.6507661042180001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[17]) as usize]
                            * (0.0066184270354830398_f64
                                - (3.4550528559056001E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[18]) as usize]
                            * (0.00362447476272098_f64 - (3.5553012761239998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[19]) as usize]
                            * (0.0095709802722574507_f64
                                - (3.4091691045337998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[20]) as usize]
                            * (0.0019362177401665999_f64
                                - (3.4554529131667998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[21]) as usize]
                            * (0.01005433027357935_f64 - (3.3878223153845002E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[22]) as usize]
                            * (0.0022171242880200401_f64 - (3.3481410137711E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[23]) as usize]
                            * (0.0091125563920799492_f64 - (3.3263425232666E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[24]) as usize]
                            * (0.0033966716903490899_f64
                                - (3.2634428038429998E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[25]) as usize]
                            * (0.0077409694824992397_f64
                                - (3.2599868802996002E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[26]) as usize]
                            * (0.0046390762677379401_f64 - (3.2131993173361E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[27]) as usize]
                            * (0.0065822299726037798_f64
                                - (3.2014977430210999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[28]) as usize]
                            * (0.00550347079924993_f64 - (3.1557153256653E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[29]) as usize]
                            * (0.0058875498137532503_f64 - (3.2041307242303E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[30]) as usize]
                            * (0.0059029389841989202_f64
                                - (3.0457857428713999E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[31]) as usize]
                            * (0.005589520104418_f64 - (3.0448053548086E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[32]) as usize]
                            * (0.0059818355763429504_f64 - (3.0715064323181E-4_f64 * applyconvL)));
                        inputSampleL -= (self.bL[(self.c[33]) as usize]
                            * (0.0055522392971411498_f64
                                - (3.0319367948553001E-4_f64 * applyconvL)));
                        break 'sw2;
                    }
                    _ => {}
                }
            }
            'sw3: {
                let __sw = console;
                match __sw {
                    1 => {
                        inputSampleR += (self.bR[(self.c[1]) as usize]
                            * (0.61283288942201319_f64 + (2.4011410669522E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[2]) as usize]
                            * (0.24036380659761222_f64 - (2.0789518206241E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[3]) as usize]
                            * (0.091046697617179165_f64
                                + (1.2829642741548001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[4]) as usize]
                            * (0.023782907685540249_f64 - (1.767364647044E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[5]) as usize]
                            * (0.028328184902759651_f64 - (1.3536187747384E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[6]) as usize]
                            * (0.032687976792159373_f64 + (1.5035126653359E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[7]) as usize]
                            * (0.040244642026555859_f64 - (1.5034923056735E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[8]) as usize]
                            * (0.018648900743186959_f64
                                + (1.4513281680641999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[9]) as usize]
                            * (0.016327319541003221_f64 - (1.5509089075614E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[10]) as usize]
                            * (0.0031890709055558898_f64
                                - (1.4784812076549999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[11]) as usize]
                            * (0.0020857346522186902_f64
                                - (1.5350520779464999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[12]) as usize]
                            * (0.0090703390151961397_f64 - (1.544296415725E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[13]) as usize]
                            * (0.0019945879414801299_f64 - (1.5595640046297E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[14]) as usize]
                            * (0.00705979153201755_f64 - (1.5730069418051001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[15]) as usize]
                            * (0.0042948897541272204_f64
                                - (1.5743697943504999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[16]) as usize]
                            * (0.0049772487870493598_f64
                                - (1.6014760011860999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[17]) as usize]
                            * (0.0050605930556235296_f64
                                - (1.6194824072465999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[18]) as usize]
                            * (0.0048343222328562103_f64
                                - (1.6329050124225001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[19]) as usize]
                            * (0.0049510042088600501_f64
                                - (1.6297509798748999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[20]) as usize]
                            * (0.0048931952055511502_f64
                                - (1.6472839684660999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[21]) as usize]
                            * (0.0048917765797030803_f64 - (1.679187586663E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[22]) as usize]
                            * (0.0048790089470704401_f64
                                - (1.6755993898533999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[23]) as usize]
                            * (0.0048623400933556103_f64 - (1.6968157345446E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[24]) as usize]
                            * (0.0048573749028873597_f64
                                - (1.7180713324431001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[25]) as usize]
                            * (0.0048410607056345503_f64
                                - (1.7251073661092001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[26]) as usize]
                            * (0.0048321942940840997_f64 - (1.7321683790891E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[27]) as usize]
                            * (0.0048201359743755001_f64
                                - (1.7392186866487999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[28]) as usize]
                            * (0.0048094962805149697_f64
                                - (1.7569098775602001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[29]) as usize]
                            * (0.0047999205560404897_f64 - (1.7746046369449E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[30]) as usize]
                            * (0.0047875075798698699_f64 - (1.7745630047554E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[31]) as usize]
                            * (0.0047782865118573999_f64
                                - (1.7958043287604001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[32]) as usize]
                            * (0.0047690654438449403_f64
                                - (1.8170456527652999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[33]) as usize]
                            * (0.0047570071241363398_f64 - (1.8099144598088E-4_f64 * applyconvR)));
                        break 'sw3;
                    }
                    2 => {
                        inputSampleR += (self.bR[(self.c[1]) as usize]
                            * (0.67887916185274055_f64 + (6.8787552301086E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[2]) as usize]
                            * (0.25671050678827934_f64 + (1.769174945449E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[3]) as usize]
                            * (0.1513583989661528_f64 + (7.4814803650429996E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[4]) as usize]
                            * (0.11813512969090802_f64 + (5.1911381213589997E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[5]) as usize]
                            * (0.083291043471664286_f64
                                + (1.8710546597940001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[6]) as usize]
                            * (0.076638174561039357_f64
                                + (2.7513590717050002E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[7]) as usize]
                            * (0.054775861521487591_f64
                                + (7.4484321267900001E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[8]) as usize]
                            * (0.055473147371877862_f64 + (1.025289931145E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[9]) as usize]
                            * (0.038229483565407112_f64
                                - (2.4979156145700002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[10]) as usize]
                            * (0.041993833408417128_f64
                                - (6.7328840674000002E-7_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[11]) as usize]
                            * (0.026957965423396939_f64
                                - (7.9670460654799998E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[12]) as usize]
                            * (0.032287150594318782_f64
                                - (5.7971181672200002E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[13]) as usize]
                            * (0.018469296898191871_f64
                                - (9.8401780494999998E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[14]) as usize]
                            * (0.025280504350459511_f64
                                - (7.0118979248400003E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[15]) as usize]
                            * (0.012078448468597651_f64 - (1.522630289356E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[16]) as usize]
                            * (0.018944643783785148_f64 - (1.20545637208E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[17]) as usize]
                            * (0.0066780440759332399_f64
                                - (1.3436042838170001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[18]) as usize]
                            * (0.014084180454731299_f64
                                - (1.2464435815040001E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[19]) as usize]
                            * (0.0022869650948156902_f64
                                - (1.5067640469270001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[20]) as usize]
                            * (0.010062778913484539_f64
                                - (9.7072307911200004E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[21]) as usize]
                            * (0.0013236837354637699_f64 + (1.188847238761E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[22]) as usize]
                            * (0.0067661571557837297_f64
                                - (1.2091298448609999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[23]) as usize]
                            * (0.0042628843841855599_f64 + (1.286836943559E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[24]) as usize]
                            * (0.0040889769863968802_f64 - (1.102542567911E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[25]) as usize]
                            * (0.0066204061938275102_f64 + (1.206328529063E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[26]) as usize]
                            * (0.0019610129418359901_f64
                                - (9.5070361498100002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[27]) as usize]
                            * (0.0084562058101034197_f64 + (1.279970295678E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[28]) as usize]
                            * (3.2595215043616002E-4_f64
                                - (9.2051824137100008E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[29]) as usize]
                            * (0.0098295773743545793_f64 + (1.177745362317E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[30]) as usize]
                            * (8.6920573760513003E-4_f64
                                + (9.1375838240399996E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[31]) as usize]
                            * (0.01079020871452061_f64 + (9.0075015369700003E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[32]) as usize]
                            * (0.0016761360633445999_f64
                                + (7.3276915103800002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[33]) as usize]
                            * (0.011380500110443319_f64
                                + (9.4690820744199993E-6_f64 * applyconvR)));
                        break 'sw3;
                    }
                    3 => {
                        inputSampleR += (self.bR[(self.c[1]) as usize]
                            * (0.20641602693167951_f64 - (7.8952185394897995E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[2]) as usize]
                            * (0.076018167024598265_f64 + (2.2786334179951E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[3]) as usize]
                            * (0.039297655600192848_f64
                                - (5.4517993246352005E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[4]) as usize]
                            * (0.0029833315771110301_f64
                                - (3.3083756545638002E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[5]) as usize]
                            * (0.0072400628230461003_f64
                                + (4.5483683460811999E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[6]) as usize]
                            * (0.030731089635060362_f64
                                - (3.8190060537422998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[7]) as usize]
                            * (0.023324346925330509_f64 + (4.0347288688932E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[8]) as usize]
                            * (0.037926068690612137_f64
                                - (3.9673687335891998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[9]) as usize]
                            * (0.02437059376675688_f64 + (3.7221210539535002E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[10]) as usize]
                            * (0.034167643119795213_f64
                                - (4.0314850796952997E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[11]) as usize]
                            * (0.017616698681021271_f64 + (3.5989484330131E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[12]) as usize]
                            * (0.025382377535230521_f64
                                - (4.0149119125394001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[13]) as usize]
                            * (0.0077073734072837701_f64
                                + (3.5462118723554999E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[14]) as usize]
                            * (0.015807062284828029_f64
                                - (3.7563141307594001E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[15]) as usize]
                            * (5.5119240005586001E-4_f64
                                - (3.5409299268971003E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[16]) as usize]
                            * (0.0081855214343876797_f64
                                - (3.6507661042180001E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[17]) as usize]
                            * (0.0066184270354830398_f64
                                - (3.4550528559056001E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[18]) as usize]
                            * (0.00362447476272098_f64 - (3.5553012761239998E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[19]) as usize]
                            * (0.0095709802722574507_f64
                                - (3.4091691045337998E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[20]) as usize]
                            * (0.0019362177401665999_f64
                                - (3.4554529131667998E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[21]) as usize]
                            * (0.01005433027357935_f64 - (3.3878223153845002E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[22]) as usize]
                            * (0.0022171242880200401_f64 - (3.3481410137711E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[23]) as usize]
                            * (0.0091125563920799492_f64 - (3.3263425232666E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[24]) as usize]
                            * (0.0033966716903490899_f64
                                - (3.2634428038429998E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[25]) as usize]
                            * (0.0077409694824992397_f64
                                - (3.2599868802996002E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[26]) as usize]
                            * (0.0046390762677379401_f64 - (3.2131993173361E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[27]) as usize]
                            * (0.0065822299726037798_f64
                                - (3.2014977430210999E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[28]) as usize]
                            * (0.00550347079924993_f64 - (3.1557153256653E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[29]) as usize]
                            * (0.0058875498137532503_f64 - (3.2041307242303E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[30]) as usize]
                            * (0.0059029389841989202_f64
                                - (3.0457857428713999E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[31]) as usize]
                            * (0.005589520104418_f64 - (3.0448053548086E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[32]) as usize]
                            * (0.0059818355763429504_f64 - (3.0715064323181E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[33]) as usize]
                            * (0.0055522392971411498_f64
                                - (3.0319367948553001E-4_f64 * applyconvR)));
                        break 'sw3;
                    }
                    4 => {
                        inputSampleR -= (self.bR[(self.c[1]) as usize]
                            * (0.25867935358656502_f64 - (4.5755657070112001E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[2]) as usize]
                            * (0.11509367290253694_f64 - (1.7494270657227999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[3]) as usize]
                            * (0.067098535758917846_f64
                                - (5.8913102597723003E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[4]) as usize]
                            * (0.018710063568516809_f64
                                - (3.3873580046449998E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[5]) as usize]
                            * (0.0079479795736046507_f64
                                - (4.4224784691202998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[6]) as usize]
                            * (0.0195692181739422_f64 - (6.7189367500760004E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[7]) as usize]
                            * (0.016821202571952049_f64
                                + (3.2857446292229998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[8]) as usize]
                            * (0.034010690398242047_f64 - (1.3634182872897E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[9]) as usize]
                            * (0.023699502682326339_f64 + (2.3112685751657E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[10]) as usize]
                            * (0.034770711781171318_f64
                                - (1.8029792231599999E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[11]) as usize]
                            * (0.02024369717958201_f64 + (1.7337813374202E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[12]) as usize]
                            * (0.02819087729102172_f64 - (2.1438538665419999E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[13]) as usize]
                            * (0.01147946743141303_f64 + (1.4424066034648999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[14]) as usize]
                            * (0.018947770114688671_f64 - (2.1549146262408E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[15]) as usize]
                            * (0.0030137033034687301_f64 + (1.3527460148394E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[16]) as usize]
                            * (0.01067147835815486_f64 - (2.0960689910867999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[17]) as usize]
                            * (0.0040271539750638399_f64 - (1.442158271247E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[18]) as usize]
                            * (0.0050222170339200498_f64
                                - (1.9805767015024001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[19]) as usize]
                            * (0.0080878853330849705_f64 - (1.6095444141931E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[20]) as usize]
                            * (0.0023269658884268302_f64
                                - (1.8384470981829001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[21]) as usize]
                            * (0.0094395082132453095_f64
                                - (1.7098987347593001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[22]) as usize]
                            * (0.0019370951720083401_f64
                                - (1.8151995939590999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[23]) as usize]
                            * (0.0089971395261265896_f64
                                - (1.7385835059947999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[24]) as usize]
                            * (0.0028058433165908899_f64
                                - (1.7742164162469999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[25]) as usize]
                            * (0.0078038100195497_f64 - (1.8002500755707999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[26]) as usize]
                            * (0.0040037031049033299_f64
                                - (1.7471691087957001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[27]) as usize]
                            * (0.0066152772818692798_f64
                                - (1.8137323370346999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[28]) as usize]
                            * (0.0049654552686451796_f64 - (1.7681872601767E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[29]) as usize]
                            * (0.00580728820997532_f64 - (1.818622038979E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[30]) as usize]
                            * (0.0054930998472566602_f64
                                - (1.7722985399074999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[31]) as usize]
                            * (0.0054219477752923901_f64
                                - (1.8486900185337999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[32]) as usize]
                            * (0.0056599208099893904_f64 - (1.8005824393118E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[33]) as usize]
                            * (0.0053212156284665598_f64
                                - (1.8643189636216001E-4_f64 * applyconvR)));
                        break 'sw3;
                    }
                    5 => {
                        inputSampleR += (self.bR[(self.c[1]) as usize]
                            * (0.5918844027455189_f64 - (8.3614696684049998E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[2]) as usize]
                            * (0.24439750948076133_f64 + (2.6516783968479999E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[3]) as usize]
                            * (0.14109876103205621_f64 - (8.4048718137200008E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[4]) as usize]
                            * (0.10053507128157971_f64 + (1.7681009645980001E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[5]) as usize]
                            * (0.058592878806262377_f64
                                - (3.6139806598899998E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[6]) as usize]
                            * (0.043374068898236598_f64
                                + (7.3594118211700002E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[7]) as usize]
                            * (0.015899006805310971_f64
                                + (2.0734738798700002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[8]) as usize]
                            * (0.01087234854973281_f64 + (7.3212341202899999E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[9]) as usize]
                            * (0.0084578242967917605_f64 - (1.33058605071E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[10]) as usize]
                            * (0.00662278586618295_f64 - (4.2459473061099997E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[11]) as usize]
                            * (0.020005921937601551_f64
                                + (6.3289687906800001E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[12]) as usize]
                            * (0.013211577771675651_f64 - (1.42117159257E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[13]) as usize]
                            * (0.022499553629882381_f64
                                + (1.6393712731699999E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[14]) as usize]
                            * (0.011964920775815039_f64
                                - (5.3538522067599996E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[15]) as usize]
                            * (0.019059174270000971_f64
                                + (1.2167288203000001E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[16]) as usize]
                            * (0.0076190948210807302_f64
                                - (3.2624289511500002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[17]) as usize]
                            * (0.013627447802562391_f64
                                + (3.5927421600300002E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[18]) as usize]
                            * (0.00200183122683721_f64 - (8.9207452791000003E-7_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[19]) as usize]
                            * (0.0083304263723931495_f64
                                + (9.4676767729400008E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[20]) as usize]
                            * (0.0025848117520722402_f64
                                - (8.7429351464000001E-7_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[21]) as usize]
                            * (0.0045974447971224401_f64
                                - (4.9519758701000004E-7_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[22]) as usize]
                            * (0.0053427703099382003_f64
                                + (3.9754784715500003E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[23]) as usize]
                            * (0.0027233291960567499_f64
                                + (4.0077229097000001E-7_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[24]) as usize]
                            * (0.00637243782359372_f64 - (1.3941907217599999E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[25]) as usize]
                            * (0.0023300159032750398_f64
                                + (4.2012991574700001E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[26]) as usize]
                            * (0.0062329672779304103_f64
                                + (1.9010664855999999E-7_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[27]) as usize]
                            * (0.0027617709637680499_f64
                                + (5.8030190138499997E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[28]) as usize]
                            * (0.0055918475486626401_f64
                                + (8.0597287792000004E-7_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[29]) as usize]
                            * (0.0034318014439591901_f64
                                - (2.4370114208500002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[30]) as usize]
                            * (0.0049332542886170103_f64
                                + (3.0098574090000002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[31]) as usize]
                            * (0.0039614082768082296_f64
                                - (5.1459681788999997E-7_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[32]) as usize]
                            * (0.0044849787990249301_f64
                                + (7.4441284174300002E-6_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[33]) as usize]
                            * (0.0042514688877207602_f64
                                - (8.2346016541999997E-7_f64 * applyconvR)));
                        break 'sw3;
                    }
                    6 => {
                        inputSampleR += (self.bR[(self.c[1]) as usize]
                            * (0.09299870608542582_f64 - (9.5823623688729996E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[2]) as usize]
                            * (0.11947847710741009_f64 - (4.5008916027700003E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[3]) as usize]
                            * (0.090716062647617945_f64 + (5.639498984741E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[4]) as usize]
                            * (0.085619827708369803_f64 - (4.964855606916E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[5]) as usize]
                            * (0.06440549220820363_f64 + (2.428052139507E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[6]) as usize]
                            * (0.059879918128407462_f64
                                + (1.0186708228999999E-6_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[7]) as usize]
                            * (0.039802331358393818_f64
                                + (3.3124300490409997E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[8]) as usize]
                            * (0.036484026308969249_f64
                                - (2.1161863811419999E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[9]) as usize]
                            * (0.018268608695252479_f64
                                + (3.1151100253960001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[10]) as usize]
                            * (0.01723968622495364_f64 - (2.4506341217180002E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[11]) as usize]
                            * (0.0018758881231672399_f64
                                + (2.8382061989680001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[12]) as usize]
                            * (0.0038179642395723698_f64
                                - (3.1558154994620002E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[13]) as usize]
                            * (0.00852092214496733_f64 - (1.702651162392E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[14]) as usize]
                            * (0.00315560292270588_f64 + (2.5478616760469999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[15]) as usize]
                            * (0.01258630914496868_f64 - (4.555319243213E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[16]) as usize]
                            * (0.0053643564896357502_f64
                                + (1.8123936571009998E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[17]) as usize]
                            * (0.01272975658159178_f64 - (4.1037753061210003E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[18]) as usize]
                            * (0.0040381897517275502_f64
                                + (3.7646154928710003E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[19]) as usize]
                            * (0.010426173668974831_f64
                                - (3.6052104260409998E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[20]) as usize]
                            * (0.0012659958339005699_f64
                                + (4.3054586688520002E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[21]) as usize]
                            * (0.0074787620768833902_f64
                                - (3.7312070189770003E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[22]) as usize]
                            * (0.0014987368917532399_f64 - (5.086601800791E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[23]) as usize]
                            * (0.0050322130948803299_f64
                                - (3.6360867827830001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[24]) as usize]
                            * (0.0034299822465582099_f64
                                - (4.1030911805060002E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[25]) as usize]
                            * (0.0035558597790311701_f64
                                - (3.6989821453999997E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[26]) as usize]
                            * (0.0043720179293481702_f64
                                - (2.7202356669390001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[27]) as usize]
                            * (0.0029921787445155602_f64
                                - (4.4469547279559999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[28]) as usize]
                            * (0.0045792465248724896_f64
                                - (3.8590657788599999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[29]) as usize]
                            * (0.0029818293489202699_f64 - (2.064710931733E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[30]) as usize]
                            * (0.0043883844154058403_f64
                                - (5.2230084248660003E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[31]) as usize]
                            * (0.00323984218794705_f64 - (3.3979875358869999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[32]) as usize]
                            * (0.00407693981307314_f64 - (3.9357724368940003E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[33]) as usize]
                            * (0.00350435348467321_f64 - (5.5254639353380002E-5_f64 * applyconvR)));
                        break 'sw3;
                    }
                    7 => {
                        inputSampleR -= (self.bR[(self.c[1]) as usize]
                            * (0.23505923670562212_f64 - (2.8312859289244998E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[2]) as usize]
                            * (0.081884367045776368_f64
                                - (8.8177213513410002E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[3]) as usize]
                            * (0.05075798481700617_f64 - (1.8817166632483E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[4]) as usize]
                            * (0.00455811821873093_f64 + (1.9229029952959999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[5]) as usize]
                            * (2.7610521433660002E-4_f64 - (1.3252525469291E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[6]) as usize]
                            * (0.035292462803466262_f64 - (2.772989223299E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[7]) as usize]
                            * (0.017841115855861359_f64 + (1.0230276997291E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[8]) as usize]
                            * (0.043949507002982981_f64
                                - (5.9106071269440002E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[9]) as usize]
                            * (0.019907707805476061_f64 + (7.640328340556E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[10]) as usize]
                            * (0.040736295697417817_f64
                                - (7.7123271170899998E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[11]) as usize]
                            * (0.01349648572795252_f64 + (5.9591305759170003E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[12]) as usize]
                            * (0.031915902480037173_f64
                                - (8.4180005751509996E-5_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[13]) as usize]
                            * (0.0034879552792476602_f64
                                + (5.4891563182379997E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[14]) as usize]
                            * (0.021984962814817668_f64
                                - (8.4716011875809994E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[15]) as usize]
                            * (0.0050477115250508898_f64
                                - (5.5250605879169997E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[16]) as usize]
                            * (0.01391075698598491_f64 - (7.9296307326069996E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[17]) as usize]
                            * (0.011427625040817169_f64
                                - (5.9670367377419999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[18]) as usize]
                            * (0.0089354181502125495_f64
                                - (7.5356977581410002E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[19]) as usize]
                            * (0.01459704973464936_f64 - (5.9691996028409999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[20]) as usize]
                            * (0.0069475513522628202_f64
                                - (6.9301270978650007E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[21]) as usize]
                            * (0.01516695630808575_f64 - (6.3658000698260005E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[22]) as usize]
                            * (0.0070591731811365096_f64
                                - (6.4972090965390006E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[23]) as usize]
                            * (0.014205012091775909_f64
                                - (6.5556545761129994E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[24]) as usize]
                            * (0.0081590565680870093_f64
                                - (6.1056225347610004E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[25]) as usize]
                            * (0.01274326525552961_f64 - (6.5426528570169994E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[26]) as usize]
                            * (0.0093714692784548792_f64
                                - (6.0512678687220003E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[27]) as usize]
                            * (0.01146573981165209_f64 - (6.3815116077489998E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[28]) as usize]
                            * (0.010212943594090069_f64
                                - (5.9303978563980001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[29]) as usize]
                            * (0.01065217095323532_f64 - (6.3715054383190004E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[30]) as usize]
                            * (0.010587511966997511_f64
                                - (6.0428574802329999E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[31]) as usize]
                            * (0.01026557827762401_f64 - (6.0077761638710001E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[32]) as usize]
                            * (0.01060929183604604_f64 - (6.1147030127259996E-5_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[33]) as usize]
                            * (0.01014533525058528_f64 - (5.963567932887E-5_f64 * applyconvR)));
                        break 'sw3;
                    }
                    8 => {
                        inputSampleR -= (self.bR[(self.c[1]) as usize]
                            * (0.20641602693167951_f64 - (7.8952185394897995E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[2]) as usize]
                            * (0.076018167024598265_f64 + (2.2786334179951E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[3]) as usize]
                            * (0.039297655600192848_f64
                                - (5.4517993246352005E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[4]) as usize]
                            * (0.0029833315771110301_f64
                                - (3.3083756545638002E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[5]) as usize]
                            * (0.0072400628230461003_f64
                                + (4.5483683460811999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[6]) as usize]
                            * (0.030731089635060362_f64
                                - (3.8190060537422998E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[7]) as usize]
                            * (0.023324346925330509_f64 + (4.0347288688932E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[8]) as usize]
                            * (0.037926068690612137_f64
                                - (3.9673687335891998E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[9]) as usize]
                            * (0.02437059376675688_f64 + (3.7221210539535002E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[10]) as usize]
                            * (0.034167643119795213_f64
                                - (4.0314850796952997E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[11]) as usize]
                            * (0.017616698681021271_f64 + (3.5989484330131E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[12]) as usize]
                            * (0.025382377535230521_f64
                                - (4.0149119125394001E-4_f64 * applyconvR)));
                        inputSampleR += (self.bR[(self.c[13]) as usize]
                            * (0.0077073734072837701_f64
                                + (3.5462118723554999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[14]) as usize]
                            * (0.015807062284828029_f64
                                - (3.7563141307594001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[15]) as usize]
                            * (5.5119240005586001E-4_f64
                                - (3.5409299268971003E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[16]) as usize]
                            * (0.0081855214343876797_f64
                                - (3.6507661042180001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[17]) as usize]
                            * (0.0066184270354830398_f64
                                - (3.4550528559056001E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[18]) as usize]
                            * (0.00362447476272098_f64 - (3.5553012761239998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[19]) as usize]
                            * (0.0095709802722574507_f64
                                - (3.4091691045337998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[20]) as usize]
                            * (0.0019362177401665999_f64
                                - (3.4554529131667998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[21]) as usize]
                            * (0.01005433027357935_f64 - (3.3878223153845002E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[22]) as usize]
                            * (0.0022171242880200401_f64 - (3.3481410137711E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[23]) as usize]
                            * (0.0091125563920799492_f64 - (3.3263425232666E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[24]) as usize]
                            * (0.0033966716903490899_f64
                                - (3.2634428038429998E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[25]) as usize]
                            * (0.0077409694824992397_f64
                                - (3.2599868802996002E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[26]) as usize]
                            * (0.0046390762677379401_f64 - (3.2131993173361E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[27]) as usize]
                            * (0.0065822299726037798_f64
                                - (3.2014977430210999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[28]) as usize]
                            * (0.00550347079924993_f64 - (3.1557153256653E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[29]) as usize]
                            * (0.0058875498137532503_f64 - (3.2041307242303E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[30]) as usize]
                            * (0.0059029389841989202_f64
                                - (3.0457857428713999E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[31]) as usize]
                            * (0.005589520104418_f64 - (3.0448053548086E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[32]) as usize]
                            * (0.0059818355763429504_f64 - (3.0715064323181E-4_f64 * applyconvR)));
                        inputSampleR -= (self.bR[(self.c[33]) as usize]
                            * (0.0055522392971411498_f64
                                - (3.0319367948553001E-4_f64 * applyconvR)));
                        break 'sw3;
                    }
                    _ => {}
                }
            }
            bridgerectifier = fabs(inputSampleL);
            bridgerectifier = (1_f64 - cos(bridgerectifier));
            if (inputSampleL > ((0) as f64)) {
                inputSampleL -= bridgerectifier;
            } else {
                inputSampleL += bridgerectifier;
            }
            bridgerectifier = fabs(inputSampleR);
            bridgerectifier = (1_f64 - cos(bridgerectifier));
            if (inputSampleR > ((0) as f64)) {
                inputSampleR -= bridgerectifier;
            } else {
                inputSampleR += bridgerectifier;
            }
            if (outgain != 1_f64) {
                inputSampleL *= outgain;
                inputSampleR *= outgain;
            }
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
