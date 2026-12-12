// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows BitGlitter: port of `libs/airwindows/src/{BitGlitter.h, BitGlitter.cpp, BitGlitterProc.cpp}` as shipped in Surge XT.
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

pub struct BitGlitter {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    ataLastSampleL: f64,
    ataHalfwaySampleL: f64,
    ataDrySampleL: f64,
    lastSampleL: f64,
    heldSampleAL: f64,
    heldSampleBL: f64,
    positionAL: f64,
    positionBL: f64,
    lastOutputSampleL: f64,
    ataLastSampleR: f64,
    ataHalfwaySampleR: f64,
    ataDrySampleR: f64,
    lastSampleR: f64,
    heldSampleAR: f64,
    heldSampleBR: f64,
    positionAR: f64,
    positionBR: f64,
    lastOutputSampleR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl BitGlitter {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(BitGlitter {
            base: AwBase::new(4),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            ataLastSampleL: 0.0,
            ataHalfwaySampleL: 0.0,
            ataDrySampleL: 0.0,
            lastSampleL: 0.0,
            heldSampleAL: 0.0,
            heldSampleBL: 0.0,
            positionAL: 0.0,
            positionBL: 0.0,
            lastOutputSampleL: 0.0,
            ataLastSampleR: 0.0,
            ataHalfwaySampleR: 0.0,
            ataDrySampleR: 0.0,
            lastSampleR: 0.0,
            heldSampleAR: 0.0,
            heldSampleBR: 0.0,
            positionAR: 0.0,
            positionBR: 0.0,
            lastOutputSampleR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
        self.ataLastSampleL = 0_f64;
        self.ataHalfwaySampleL = 0_f64;
        self.lastSampleL = 0_f64;
        self.heldSampleAL = 0_f64;
        self.positionAL = 0_f64;
        self.heldSampleBL = 0_f64;
        self.positionBL = 0_f64;
        self.lastOutputSampleL = 0_f64;
        self.ataLastSampleR = 0_f64;
        self.ataHalfwaySampleR = 0_f64;
        self.lastSampleR = 0_f64;
        self.heldSampleAR = 0_f64;
        self.positionAR = 0_f64;
        self.heldSampleBR = 0_f64;
        self.positionBR = 0_f64;
        self.lastOutputSampleR = 0_f64;
    }
}

impl AirWin for BitGlitter {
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
                    vst_strncpy(text, "Input Gain");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Glitter");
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
                    self.base.float2string(
                        (((((if isExternal { extVal } else { self.A }) as f64) * 36_f64) - 18_f64)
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
            let __any = matches!(__sw, 0 | 2);
            if __ft || matches!(__sw, 0 | 2) {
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

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        if ((index == 0) || (index == 2)) {
            return true;
        }
        return false;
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
        let mut factor: f64 = (((self.B) as f64) + 1_f64);
        factor = (pow(factor, ((7) as f64)) + 2_f64);
        let mut divvy: i32 = ((factor * overallscale) as i32);
        let mut rateA: f64 = (1_f64 / ((divvy) as f64));
        let mut rezA: f64 = 0.0016666666666667_f64;
        let mut rateB: f64 = (1.6180339887499999_f64 / ((divvy) as f64));
        let mut rezB: f64 = 0.0026666666666667_f64;
        let mut offset: f64 = 0.0;
        let mut ingain: f64 = pow(10_f64, (((((self.A) as f64) * 36_f64) - 18_f64) / 14_f64));
        let mut outgain: f64 = pow(10_f64, (((((self.C) as f64) * 36_f64) - 18_f64) / 14_f64));
        let mut wet: f64 = ((self.D) as f64);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            inputSampleL *= ingain;
            inputSampleR *= ingain;
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            }
            inputSampleL *= 1.2533141373154999_f64;
            inputSampleL = (sin((inputSampleL * fabs(inputSampleL)))
                / (if (inputSampleL == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(inputSampleL)
                }));
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            }
            inputSampleR *= 1.2533141373154999_f64;
            inputSampleR = (sin((inputSampleR * fabs(inputSampleR)))
                / (if (inputSampleR == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(inputSampleR)
                }));
            self.ataDrySampleL = inputSampleL;
            self.ataHalfwaySampleL = ((inputSampleL + self.ataLastSampleL) / 2_f64);
            self.ataLastSampleL = inputSampleL;
            self.ataDrySampleR = inputSampleR;
            self.ataHalfwaySampleR = ((inputSampleR + self.ataLastSampleR) / 2_f64);
            self.ataLastSampleR = inputSampleR;
            self.positionAL += rateA;
            let mut outputSampleL: f64 = self.heldSampleAL;
            if (self.positionAL > 1_f64) {
                self.positionAL -= 1_f64;
                self.heldSampleAL = ((self.lastSampleL * self.positionAL)
                    + (inputSampleL * (((1) as f64) - self.positionAL)));
                outputSampleL = ((outputSampleL * 0.5_f64) + (self.heldSampleAL * 0.5_f64));
            }
            if (outputSampleL > ((0) as f64)) {
                offset = outputSampleL;
                while (offset > ((0) as f64)) {
                    offset -= rezA;
                }
                outputSampleL -= offset;
            }
            if (outputSampleL < ((0) as f64)) {
                offset = outputSampleL;
                while (offset < ((0) as f64)) {
                    offset += rezA;
                }
                outputSampleL -= offset;
            }
            outputSampleL *= (1_f64 - rezA);
            if (fabs(outputSampleL) < rezA) {
                outputSampleL = 0_f64;
            }
            inputSampleL = outputSampleL;
            self.positionAR += rateA;
            let mut outputSampleR: f64 = self.heldSampleAR;
            if (self.positionAR > 1_f64) {
                self.positionAR -= 1_f64;
                self.heldSampleAR = ((self.lastSampleR * self.positionAR)
                    + (inputSampleR * (((1) as f64) - self.positionAR)));
                outputSampleR = ((outputSampleR * 0.5_f64) + (self.heldSampleAR * 0.5_f64));
            }
            if (outputSampleR > ((0) as f64)) {
                offset = outputSampleR;
                while (offset > ((0) as f64)) {
                    offset -= rezA;
                }
                outputSampleR -= offset;
            }
            if (outputSampleR < ((0) as f64)) {
                offset = outputSampleR;
                while (offset < ((0) as f64)) {
                    offset += rezA;
                }
                outputSampleR -= offset;
            }
            outputSampleR *= (1_f64 - rezA);
            if (fabs(outputSampleR) < rezA) {
                outputSampleR = 0_f64;
            }
            inputSampleR = outputSampleR;
            self.positionBL += rateB;
            outputSampleL = self.heldSampleBL;
            if (self.positionBL > 1_f64) {
                self.positionBL -= 1_f64;
                self.heldSampleBL = ((self.lastSampleL * self.positionBL)
                    + (self.ataHalfwaySampleL * (((1) as f64) - self.positionBL)));
                outputSampleL = ((outputSampleL * 0.5_f64) + (self.heldSampleBL * 0.5_f64));
            }
            if (outputSampleL > ((0) as f64)) {
                offset = outputSampleL;
                while (offset > ((0) as f64)) {
                    offset -= rezB;
                }
                outputSampleL -= offset;
            }
            if (outputSampleL < ((0) as f64)) {
                offset = outputSampleL;
                while (offset < ((0) as f64)) {
                    offset += rezB;
                }
                outputSampleL -= offset;
            }
            outputSampleL *= (1_f64 - rezB);
            if (fabs(outputSampleL) < rezB) {
                outputSampleL = 0_f64;
            }
            self.ataHalfwaySampleL = outputSampleL;
            self.positionBR += rateB;
            outputSampleR = self.heldSampleBR;
            if (self.positionBR > 1_f64) {
                self.positionBR -= 1_f64;
                self.heldSampleBR = ((self.lastSampleR * self.positionBR)
                    + (self.ataHalfwaySampleR * (((1) as f64) - self.positionBR)));
                outputSampleR = ((outputSampleR * 0.5_f64) + (self.heldSampleBR * 0.5_f64));
            }
            if (outputSampleR > ((0) as f64)) {
                offset = outputSampleR;
                while (offset > ((0) as f64)) {
                    offset -= rezB;
                }
                outputSampleR -= offset;
            }
            if (outputSampleR < ((0) as f64)) {
                offset = outputSampleR;
                while (offset < ((0) as f64)) {
                    offset += rezB;
                }
                outputSampleR -= offset;
            }
            outputSampleR *= (1_f64 - rezB);
            if (fabs(outputSampleR) < rezB) {
                outputSampleR = 0_f64;
            }
            self.ataHalfwaySampleR = outputSampleR;
            inputSampleL += self.ataHalfwaySampleL;
            inputSampleL /= 2_f64;
            inputSampleR += self.ataHalfwaySampleR;
            inputSampleR /= 2_f64;
            outputSampleL = ((inputSampleL * (1_f64 - (wet / ((2) as f64))))
                + (self.lastOutputSampleL * (wet / ((2) as f64))));
            self.lastOutputSampleL = inputSampleL;
            outputSampleL *= outgain;
            outputSampleR = ((inputSampleR * (1_f64 - (wet / ((2) as f64))))
                + (self.lastOutputSampleR * (wet / ((2) as f64))));
            self.lastOutputSampleR = inputSampleR;
            outputSampleR *= outgain;
            if (wet < 1_f64) {
                outputSampleL = ((drySampleL * (1_f64 - wet)) + (outputSampleL * wet));
                outputSampleR = ((drySampleR * (1_f64 - wet)) + (outputSampleR * wet));
            }
            outputs0[out1] = ((outputSampleL) as f32);
            outputs1[out2] = ((outputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
