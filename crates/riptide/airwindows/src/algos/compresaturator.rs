// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Compresaturator: port of `libs/airwindows/src/{Compresaturator.h, Compresaturator.cpp, CompresaturatorProc.cpp}` as shipped in Surge XT.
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

pub struct Compresaturator {
    pub base: AwBase,
    fpd: u32,
    dCount: i32,
    dL: Vec<f32>,
    lastWidthL: i32,
    padFactorL: f64,
    dR: Vec<f32>,
    lastWidthR: i32,
    padFactorR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl Compresaturator {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Compresaturator {
            base: AwBase::new(5),
            fpd: 0,
            dCount: 0,
            dL: vec![0.0; 11000],
            lastWidthL: 0,
            padFactorL: 0.0,
            dR: vec![0.0; 11000],
            lastWidthR: 0,
            padFactorR: 0.0,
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
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((1_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 10990) {
                self.dL[(count) as usize] = ((0_f64) as f32);
                self.dR[(count) as usize] = ((0_f64) as f32);
                count = count.wrapping_add(1);
            }
        }
        self.dCount = 0;
        self.lastWidthL = 500;
        self.padFactorL = ((0) as f64);
        self.lastWidthR = 500;
        self.padFactorR = ((0) as f64);
        self.fpd = ((17) as u32);
    }
}

impl AirWin for Compresaturator {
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
                    vst_strncpy(text, "Drive");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Clamp");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Expand");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Output");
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
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2 | 3 | 4);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                self.base.float2string(
                    (((((if isExternal { extVal } else { self.A }) as f64) * 24_f64) - 12_f64)
                        as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.B }) as f64) * 100_f64) as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                {
                    let mut val: f32 = (if isExternal { extVal } else { self.C });
                    self.base.int2string(
                        ((round(((((val * val) * val) as f64) * 5000_f64))) as i32),
                        text,
                    );
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 3) {
                __ft = true;
                self.base
                    .db2string((if isExternal { extVal } else { self.D }), text);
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
            if __ft || !__any {
                __ft = true;
                break 'sw1;
            }
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        txt: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(txt);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 2 | 3);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    (*f) = (((v + 12_f64) / 24_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                {
                    (*f) = ((cbrt((v / 5000_f64))) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 3) {
                __ft = true;
                {
                    (*f) = string2db(txt, ((v) as f32));
                    break 'sw1;
                }
            }
            if __ft || !__any {
                __ft = true;
                {
                    (*f) = ((v / 100_f64) as f32);
                    break 'sw1;
                }
            }
        }
        return true;
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return (index == 0);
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
                    vst_strncpy(text, "samples");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "dB");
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
        let mut inputgain: f64 = pow(10_f64, (((((self.A) as f64) * 24_f64) - 12_f64) / 20_f64));
        let mut satComp: f64 = (((self.B) as f64) * 2_f64);
        let mut widestRange: i32 = ((((self.C * self.C) * self.C) * ((5000) as f32)) as i32);
        if (widestRange < 50) {
            widestRange = 50;
        }
        satComp += ((((widestRange) as f64) / 3000_f64) * satComp);
        let mut output: f64 = ((self.D) as f64);
        let mut wet: f64 = ((self.E) as f64);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            if ((self.dCount < 1) || (self.dCount > 5000)) {
                self.dCount = 5000;
            }
            let mut temp: f64 = inputSampleL;
            let mut variSpeed: f64 =
                (1_f64 + ((self.padFactorL / ((self.lastWidthL) as f64)) * satComp));
            if (variSpeed < 1_f64) {
                variSpeed = 1_f64;
            }
            let mut totalgain: f64 = (inputgain / variSpeed);
            if (totalgain != 1_f64) {
                inputSampleL *= totalgain;
                if (totalgain < 1_f64) {
                    temp *= totalgain;
                }
            }
            let mut bridgerectifier: f64 = fabs(inputSampleL);
            let mut overspill: f64 = ((0) as f64);
            let mut targetWidth: i32 = widestRange;
            if (bridgerectifier < 0.01_f64) {
                self.padFactorL *= 0.99990000000000001_f64;
            }
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
                targetWidth = 8;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = bridgerectifier;
                overspill = (temp - bridgerectifier);
            }
            if (inputSampleL < ((0) as f64)) {
                inputSampleL = (-bridgerectifier);
                overspill = ((-temp) - bridgerectifier);
            }
            temp = inputSampleR;
            variSpeed = (1_f64 + ((self.padFactorR / ((self.lastWidthR) as f64)) * satComp));
            if (variSpeed < 1_f64) {
                variSpeed = 1_f64;
            }
            totalgain = (inputgain / variSpeed);
            if (totalgain != 1_f64) {
                inputSampleR *= totalgain;
                if (totalgain < 1_f64) {
                    temp *= totalgain;
                }
            }
            bridgerectifier = fabs(inputSampleR);
            overspill = ((0) as f64);
            targetWidth = widestRange;
            if (bridgerectifier < 0.01_f64) {
                self.padFactorR *= 0.99990000000000001_f64;
            }
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
                targetWidth = 8;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = bridgerectifier;
                overspill = (temp - bridgerectifier);
            }
            if (inputSampleR < ((0) as f64)) {
                inputSampleR = (-bridgerectifier);
                overspill = ((-temp) - bridgerectifier);
            }
            self.dL[((self.dCount).wrapping_add(5000)) as usize] = {
                let __t = ((overspill * satComp) as f32);
                self.dL[(self.dCount) as usize] = __t;
                __t
            };
            self.dR[((self.dCount).wrapping_add(5000)) as usize] = {
                let __t = ((overspill * satComp) as f32);
                self.dR[(self.dCount) as usize] = __t;
                __t
            };
            self.dCount = self.dCount.wrapping_sub(1);
            self.padFactorL += ((self.dL[(self.dCount) as usize]) as f64);
            let mut randy: f64 = (((self.base.rand()) as f64) / ((2147483647) as f64));
            if ((((targetWidth) as f64) * randy) > ((self.lastWidthL) as f64)) {
                self.lastWidthL = (self.lastWidthL).wrapping_add(1);
            } else {
                self.padFactorL -=
                    ((self.dL[((self.dCount).wrapping_add(self.lastWidthL)) as usize]) as f64);
                if (targetWidth < self.lastWidthL) {
                    self.lastWidthL = (self.lastWidthL).wrapping_sub(1);
                    if (self.lastWidthL < 2) {
                        self.lastWidthL = 2;
                    }
                    self.padFactorL -=
                        ((self.dL[((self.dCount).wrapping_add(self.lastWidthL)) as usize]) as f64);
                }
            }
            if (self.padFactorL < ((0) as f64)) {
                self.padFactorL = ((0) as f64);
            }
            self.padFactorR += ((self.dR[(self.dCount) as usize]) as f64);
            randy = (((self.base.rand()) as f64) / ((2147483647) as f64));
            if ((((targetWidth) as f64) * randy) > ((self.lastWidthR) as f64)) {
                self.lastWidthR = (self.lastWidthR).wrapping_add(1);
            } else {
                self.padFactorR -=
                    ((self.dR[((self.dCount).wrapping_add(self.lastWidthR)) as usize]) as f64);
                if (targetWidth < self.lastWidthR) {
                    self.lastWidthR = (self.lastWidthR).wrapping_sub(1);
                    if (self.lastWidthR < 2) {
                        self.lastWidthR = 2;
                    }
                    self.padFactorR -=
                        ((self.dR[((self.dCount).wrapping_add(self.lastWidthR)) as usize]) as f64);
                }
            }
            if (self.padFactorR < ((0) as f64)) {
                self.padFactorR = ((0) as f64);
            }
            if (output < 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
            }
            if (wet < 1_f64) {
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
