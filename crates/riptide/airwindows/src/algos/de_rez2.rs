// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows DeRez2: port of `libs/airwindows/src/{DeRez2.h, DeRez2.cpp, DeRez2Proc.cpp}` as shipped in Surge XT.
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

pub struct DeRez2 {
    pub base: AwBase,
    lastSampleL: f64,
    heldSampleL: f64,
    lastDrySampleL: f64,
    lastOutputSampleL: f64,
    lastSampleR: f64,
    heldSampleR: f64,
    lastDrySampleR: f64,
    lastOutputSampleR: f64,
    position: f64,
    incrementA: f64,
    incrementB: f64,
    fpd: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl DeRez2 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(DeRez2 {
            base: AwBase::new(4),
            lastSampleL: 0.0,
            heldSampleL: 0.0,
            lastDrySampleL: 0.0,
            lastOutputSampleL: 0.0,
            lastSampleR: 0.0,
            heldSampleR: 0.0,
            lastDrySampleR: 0.0,
            lastOutputSampleR: 0.0,
            position: 0.0,
            incrementA: 0.0,
            incrementB: 0.0,
            fpd: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((1_f64) as f32);
        self.B = ((1_f64) as f32);
        self.C = ((1_f64) as f32);
        self.D = ((1_f64) as f32);
        self.lastSampleL = 0_f64;
        self.heldSampleL = 0_f64;
        self.lastDrySampleL = 0_f64;
        self.lastOutputSampleL = 0_f64;
        self.lastSampleR = 0_f64;
        self.heldSampleR = 0_f64;
        self.lastDrySampleR = 0_f64;
        self.lastOutputSampleR = 0_f64;
        self.position = 0_f64;
        self.incrementA = 0_f64;
        self.incrementB = 0_f64;
        self.fpd = ((17) as u32);
    }
}

impl AirWin for DeRez2 {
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
                    vst_strncpy(text, "Sample Rate");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Resolution");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Hardness");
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
        let mut targetA: f64 = (pow(((self.A) as f64), ((3) as f64)) + 5.0000000000000001E-4_f64);
        if (targetA > 1_f64) {
            targetA = 1_f64;
        }
        let mut soften: f64 = ((1_f64 + targetA) / ((2) as f64));
        let mut targetB: f64 = (pow((1_f64 - ((self.B) as f64)), ((3) as f64)) / ((3) as f64));
        let mut hard: f64 = ((self.C) as f64);
        let mut wet: f64 = ((self.D) as f64);
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        targetA /= overallscale;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.incrementA = (((self.incrementA * 999_f64) + targetA) / 1000_f64);
            self.incrementB = (((self.incrementB * 999_f64) + targetB) / 1000_f64);
            self.position += self.incrementA;
            let mut outputSampleL: f64 = self.heldSampleL;
            let mut outputSampleR: f64 = self.heldSampleR;
            if (self.position > 1_f64) {
                self.position -= 1_f64;
                self.heldSampleL =
                    ((self.lastSampleL * self.position) + (inputSampleL * (1_f64 - self.position)));
                outputSampleL = ((outputSampleL * (1_f64 - soften)) + (self.heldSampleL * soften));
                self.heldSampleR =
                    ((self.lastSampleR * self.position) + (inputSampleR * (1_f64 - self.position)));
                outputSampleR = ((outputSampleR * (1_f64 - soften)) + (self.heldSampleR * soften));
            }
            inputSampleL = outputSampleL;
            inputSampleR = outputSampleR;
            let mut tempL: f64 = inputSampleL;
            let mut tempR: f64 = inputSampleR;
            if (inputSampleL != self.lastOutputSampleL) {
                tempL = inputSampleL;
                inputSampleL = ((inputSampleL * hard) + (self.lastDrySampleL * (1_f64 - hard)));
                self.lastOutputSampleL = tempL;
            } else {
                self.lastOutputSampleL = inputSampleL;
            }
            if (inputSampleR != self.lastOutputSampleR) {
                tempR = inputSampleR;
                inputSampleR = ((inputSampleR * hard) + (self.lastDrySampleR * (1_f64 - hard)));
                self.lastOutputSampleR = tempR;
            } else {
                self.lastOutputSampleR = inputSampleR;
            }
            self.lastDrySampleL = drySampleL;
            self.lastDrySampleR = drySampleR;
            tempL = inputSampleL;
            tempR = inputSampleR;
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
            if (inputSampleL > ((0) as f64)) {
                inputSampleL =
                    (log((1_f64 + (((255) as f64) * fabs(inputSampleL)))) / log(((256) as f64)));
            }
            if (inputSampleL < ((0) as f64)) {
                inputSampleL =
                    ((-log((1_f64 + (((255) as f64) * fabs(inputSampleL))))) / log(((256) as f64)));
            }
            if (inputSampleR > ((0) as f64)) {
                inputSampleR =
                    (log((1_f64 + (((255) as f64) * fabs(inputSampleR)))) / log(((256) as f64)));
            }
            if (inputSampleR < ((0) as f64)) {
                inputSampleR =
                    ((-log((1_f64 + (((255) as f64) * fabs(inputSampleR))))) / log(((256) as f64)));
            }
            inputSampleL = ((tempL * hard) + (inputSampleL * (1_f64 - hard)));
            inputSampleR = ((tempR * hard) + (inputSampleR * (1_f64 - hard)));
            tempL = inputSampleL;
            tempR = inputSampleR;
            if (self.incrementB > 5.0000000000000001E-4_f64) {
                if (inputSampleL > ((0) as f64)) {
                    tempL = inputSampleL;
                    while (tempL > ((0) as f64)) {
                        tempL -= self.incrementB;
                    }
                    inputSampleL -= tempL;
                }
                if (inputSampleR > ((0) as f64)) {
                    tempR = inputSampleR;
                    while (tempR > ((0) as f64)) {
                        tempR -= self.incrementB;
                    }
                    inputSampleR -= tempR;
                }
                if (inputSampleL < ((0) as f64)) {
                    tempL = inputSampleL;
                    while (tempL < ((0) as f64)) {
                        tempL += self.incrementB;
                    }
                    inputSampleL -= tempL;
                }
                if (inputSampleR < ((0) as f64)) {
                    tempR = inputSampleR;
                    while (tempR < ((0) as f64)) {
                        tempR += self.incrementB;
                    }
                    inputSampleR -= tempR;
                }
                inputSampleL *= (1_f64 - self.incrementB);
                inputSampleR *= (1_f64 - self.incrementB);
            }
            tempL = inputSampleL;
            tempR = inputSampleR;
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
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = ((pow(((256) as f64), fabs(inputSampleL)) - 1_f64) / ((255) as f64));
            }
            if (inputSampleL < ((0) as f64)) {
                inputSampleL =
                    ((-(pow(((256) as f64), fabs(inputSampleL)) - 1_f64)) / ((255) as f64));
            }
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = ((pow(((256) as f64), fabs(inputSampleR)) - 1_f64) / ((255) as f64));
            }
            if (inputSampleR < ((0) as f64)) {
                inputSampleR =
                    ((-(pow(((256) as f64), fabs(inputSampleR)) - 1_f64)) / ((255) as f64));
            }
            inputSampleL = ((tempL * hard) + (inputSampleL * (1_f64 - hard)));
            inputSampleR = ((tempR * hard) + (inputSampleR * (1_f64 - hard)));
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
            }
            self.lastSampleL = drySampleL;
            self.lastSampleR = drySampleR;
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
